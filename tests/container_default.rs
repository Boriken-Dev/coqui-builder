// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `#[map(default)]` on a struct: a field that names no default of its own
//! takes its default from `<Struct as Default>::default()` in the description
//! and when filling; a field's own default wins, and `Option`, `skip` and
//! `flatten` are untouched.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use coqui_builder::describe::{Field, Kind};
use coqui_builder::{
    Builder, Check, Datum, Describe, Description, NonDefault, Partial, Profile, Shown, non_defaults,
};

fn field<'a>(description: &'a Description, key: &str) -> &'a Field {
    match description.kind() {
        Kind::Group(group) => group.field(key).unwrap_or_else(|| panic!("no field {key}")),
        other => panic!("not a group: {other:?}"),
    }
}

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct Limits {
    name: String,
    channels: u32,
    tags: Vec<String>,
    /// A field's own `#[map(default = ..)]` wins over the struct's.
    #[map(default = 99)]
    retries: u32,
    /// A field's own `#[map(default)]` wins over the struct's.
    #[map(default)]
    backoff: u32,
    /// A field's `#[schema(default = ..)]` wins over the struct's.
    #[schema(default = 7)]
    max_idle: u32,
    /// An `Option` stays absent when `None`, whatever the struct's is.
    note: Option<String>,
    /// A `skip` field stays built from its own `Default`, not the struct's.
    #[map(skip)]
    cached: String,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            name: "unnamed".into(),
            channels: 8,
            tags: vec!["base".into()],
            retries: 3,
            backoff: 5,
            max_idle: 12,
            note: Some("never read".into()),
            cached: "from-owner".into(),
        }
    }
}

#[test]
fn an_absent_field_reads_as_the_structs_default() {
    let built = Partial::<Limits>::new().build().unwrap();
    assert_eq!(
        built,
        Limits {
            name: "unnamed".into(),
            channels: 8,
            tags: vec!["base".into()],
            retries: 99,
            backoff: 0,
            max_idle: 7,
            note: None,
            cached: String::new(),
        }
    );

    let mut some = Partial::<Limits>::new();
    some.set("channels", "2").unwrap();
    some.set("note", "hi").unwrap();
    let read = some.build().unwrap();
    assert_eq!(
        (read.channels, read.name.as_str(), read.note.as_deref()),
        (2, "unnamed", Some("hi"))
    );
}

#[test]
fn the_description_default_of_each_field_is_the_structs_default() {
    let d = Limits::description();
    for key in ["name", "channels", "tags", "retries", "backoff", "max_idle"] {
        assert!(!field(&d, key).required, "{key}");
    }
    assert_eq!(field(&d, "name").default.as_deref(), Some("unnamed"));
    assert_eq!(field(&d, "channels").default.as_deref(), Some("8"));
    assert_eq!(field(&d, "retries").default.as_deref(), Some("99"));
    assert_eq!(field(&d, "backoff").default.as_deref(), Some("0"));
    assert_eq!(field(&d, "max_idle").default.as_deref(), Some("7"));
    assert_eq!(
        field(&d, "tags").default_items.as_deref(),
        Some(&["base".to_string()][..])
    );

    let note = field(&d, "note");
    assert!(note.optional);
    assert!(!note.required);
    assert!(note.default.is_none());

    match d.kind() {
        Kind::Group(g) => assert!(g.field("cached").is_none()),
        other => panic!("not a group: {other:?}"),
    }

    let built = Partial::<Limits>::new().build().unwrap();
    assert!(non_defaults(&built).is_empty());
    assert!(Profile::defaults::<Limits>().verify(&built).is_met());

    let mut changed = Partial::<Limits>::new();
    changed.set("channels", "2").unwrap();
    let changed = changed.build().unwrap();
    assert_eq!(
        non_defaults(&changed),
        vec![NonDefault::new(
            "channels",
            Shown::One(Datum::new("u32", "2")),
            Shown::One(Datum::new("u32", "8")),
        )]
    );
}

#[derive(Describe, Debug, PartialEq)]
struct FlattenedInner {
    required_key: u32,
    #[map(default = 2)]
    optional_key: u32,
}

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct WithFlatten {
    own: u32,
    #[map(flatten)]
    inner: FlattenedInner,
}

impl Default for WithFlatten {
    fn default() -> Self {
        WithFlatten {
            own: 42,
            inner: FlattenedInner {
                required_key: 100,
                optional_key: 200,
            },
        }
    }
}

#[test]
fn a_flattened_field_is_untouched() {
    let missing = Partial::<WithFlatten>::new().build().unwrap_err();
    assert_eq!(missing.to_string(), "missing settings: required_key");

    let mut p = Partial::<WithFlatten>::new();
    p.set("required_key", "10").unwrap();
    assert_eq!(
        p.build().unwrap(),
        WithFlatten {
            own: 42,
            inner: FlattenedInner {
                required_key: 10,
                optional_key: 2,
            },
        }
    );
}

mod hex_bytes {
    use coqui_builder::describe::LeafError;

    pub const TYPE: &str = "Hex";

    pub fn to_text(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn from_text(text: &str) -> Result<Vec<u8>, LeafError> {
        if !text.len().is_multiple_of(2) {
            return Err(LeafError::Invalid { type_name: TYPE });
        }
        (0..text.len())
            .step_by(2)
            .map(|i| {
                u8::from_str_radix(&text[i..i + 2], 16)
                    .map_err(|_| LeafError::Invalid { type_name: TYPE })
            })
            .collect()
    }
}

#[derive(Describe, Debug, PartialEq)]
struct Nested {
    host: String,
    port: u16,
}

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct RichFields {
    #[map(with = hex_bytes)]
    token: Vec<u8>,
    #[map(as_text)]
    addr: Ipv4Addr,
    #[map(as_text)]
    peers: Vec<Ipv4Addr>,
    #[map(default = Some(Duration::from_secs(30)), none = "never")]
    timeout: Option<Duration>,
    nested: Nested,
}

impl Default for RichFields {
    fn default() -> Self {
        RichFields {
            token: vec![0xab, 0xcd],
            addr: Ipv4Addr::new(10, 0, 0, 1),
            peers: vec![Ipv4Addr::new(10, 0, 0, 2)],
            timeout: Some(Duration::from_secs(5)),
            nested: Nested {
                host: "localhost".into(),
                port: 8080,
            },
        }
    }
}

#[test]
fn codec_nested_and_option_none_work_with_struct_default() {
    let d = RichFields::description();
    assert_eq!(field(&d, "token").default.as_deref(), Some("abcd"));
    assert_eq!(field(&d, "addr").default.as_deref(), Some("10.0.0.1"));
    assert_eq!(
        field(&d, "peers").default_items.as_deref(),
        Some(&["10.0.0.2".to_string()][..])
    );
    assert_eq!(field(&d, "timeout").default.as_deref(), Some("30s"));
    let nested = &field(&d, "nested").description;
    assert_eq!(field(nested, "host").default.as_deref(), Some("localhost"));
    assert_eq!(field(nested, "port").default.as_deref(), Some("8080"));
    assert!(!field(nested, "host").required);

    let built = Partial::<RichFields>::new().build().unwrap();
    assert_eq!(
        built,
        RichFields {
            token: vec![0xab, 0xcd],
            addr: Ipv4Addr::new(10, 0, 0, 1),
            peers: vec![Ipv4Addr::new(10, 0, 0, 2)],
            timeout: Some(Duration::from_secs(30)),
            nested: Nested {
                host: "localhost".into(),
                port: 8080,
            },
        }
    );
}

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct Generic<T> {
    value: T,
    count: u32,
}

impl<T: Default> Default for Generic<T> {
    fn default() -> Self {
        Generic {
            value: T::default(),
            count: 4,
        }
    }
}

#[test]
fn generic_struct_and_builder_work_with_struct_default() {
    let built = Partial::<Generic<u16>>::new().build().unwrap();
    assert_eq!(built, Generic { value: 0, count: 4 });

    #[derive(Debug, PartialEq)]
    struct App {
        limits: Limits,
    }

    #[derive(Builder)]
    #[builder(build = App)]
    struct AppParts {
        limits: Limits,
    }

    impl From<AppParts> for App {
        fn from(parts: AppParts) -> Self {
            App {
                limits: parts.limits,
            }
        }
    }

    let app = App::builder().channels(16).build().unwrap();
    assert_eq!(app.limits.channels, 16);
    assert_eq!(app.limits.name, "unnamed");
    assert_eq!(app.limits.retries, 99);
}

static CALLS: AtomicUsize = AtomicUsize::new(0);

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct Counted {
    a: u32,
    b: u32,
    c: u32,
}

impl Default for Counted {
    fn default() -> Self {
        CALLS.fetch_add(1, Ordering::Relaxed);
        Counted { a: 1, b: 2, c: 3 }
    }
}

#[test]
fn structs_default_is_called_once_per_description_or_fill() {
    CALLS.store(0, Ordering::Relaxed);
    let _ = Counted::description();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);

    CALLS.store(0, Ordering::Relaxed);
    let _ = <Counted as Describe>::Fill::default();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);

    CALLS.store(0, Ordering::Relaxed);
    let built = Partial::<Counted>::new().build().unwrap();
    assert_eq!(CALLS.load(Ordering::Relaxed), 2);
    assert_eq!(built, Counted { a: 1, b: 2, c: 3 });
}

#[test]
fn a_struct_that_is_not_defaulted_still_requires_its_fields() {
    #[derive(Describe, Debug)]
    struct Plain {
        a: u32,
    }
    let missing = Partial::<Plain>::new().build().unwrap_err();
    assert_eq!(missing.to_string(), "missing settings: a");
}

#[derive(Describe, Debug, PartialEq)]
#[map(default)]
struct Notes {
    count: u32,
    note: Option<String>,
}

impl Default for Notes {
    fn default() -> Self {
        Notes {
            count: 4,
            note: Some("from the default".into()),
        }
    }
}

#[test]
fn an_option_field_stays_none_when_absent_though_the_default_holds_some() {
    let built = Partial::<Notes>::new().build().unwrap();
    assert_eq!(
        built,
        Notes {
            count: 4,
            note: None
        }
    );
}
