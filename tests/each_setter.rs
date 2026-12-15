// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `#[builder(input, each = name)]`: a collection input gets a method that adds one item,
//! beside the setter that sets the whole collection.

use std::collections::{BTreeMap, BTreeSet};

use coqui_builder::{Builder, Describe};

#[derive(Describe, Debug, Clone, PartialEq)]
struct Knobs {
    #[map(default = 1)]
    port: u16,
}

#[derive(Debug, PartialEq)]
struct Dialer {
    port: u16,
    headers: Vec<(String, String)>,
    ports: Vec<u16>,
    tags: BTreeSet<String>,
    limits: BTreeMap<String, u32>,
    extra: Option<Vec<String>>,
}

#[derive(Builder)]
#[builder(build = Dialer)]
struct DialerParts {
    settings: Knobs,
    #[builder(input, each = header_pair)]
    headers: Vec<(String, String)>,
    #[builder(input, each = port_of)]
    ports: Vec<u16>,
    #[builder(input, each = tag)]
    tags: BTreeSet<String>,
    #[builder(input, each = limit)]
    limits: BTreeMap<String, u32>,
    #[builder(input, each = extra_item)]
    extra: Option<Vec<String>>,
}

impl From<DialerParts> for Dialer {
    fn from(parts: DialerParts) -> Dialer {
        Dialer {
            port: parts.settings.port,
            headers: parts.headers,
            ports: parts.ports,
            tags: parts.tags,
            limits: parts.limits,
            extra: parts.extra,
        }
    }
}

impl DialerBuilder {
    /// A header by name and value: the two-argument form is written over the generated method,
    /// which takes the pair.
    fn header(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.header_pair((name.into(), value.into()))
    }
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

#[test]
fn three_each_calls_build_three_items_in_order() {
    let dialer = Dialer::builder()
        .header_pair(pair("a", "1"))
        .header_pair(pair("b", "2"))
        .header_pair(pair("c", "3"))
        .build()
        .unwrap();
    assert_eq!(
        dialer.headers,
        vec![pair("a", "1"), pair("b", "2"), pair("c", "3")]
    );
}

#[test]
fn the_whole_collection_setter_followed_by_each_appends() {
    let dialer = Dialer::builder()
        .headers(vec![pair("a", "1"), pair("b", "2")])
        .header_pair(pair("c", "3"))
        .build()
        .unwrap();
    assert_eq!(
        dialer.headers,
        vec![pair("a", "1"), pair("b", "2"), pair("c", "3")]
    );
}

#[test]
fn the_whole_collection_setter_after_each_replaces_what_was_added() {
    let dialer = Dialer::builder()
        .header_pair(pair("a", "1"))
        .headers(vec![pair("z", "9")])
        .build()
        .unwrap();
    assert_eq!(dialer.headers, vec![pair("z", "9")]);
}

#[test]
fn a_hand_written_two_argument_method_calls_the_generated_one_with_a_pair() {
    let dialer = Dialer::builder()
        .header("a", "1")
        .header("b", String::from("2"))
        .build()
        .unwrap();
    assert_eq!(dialer.headers, vec![pair("a", "1"), pair("b", "2")]);
}

#[test]
fn an_input_that_was_never_set_is_empty_not_missing() {
    let dialer = Dialer::builder().build().unwrap();
    assert_eq!(dialer.port, 1);
    assert!(dialer.headers.is_empty());
    assert!(dialer.ports.is_empty());
    assert!(dialer.tags.is_empty());
    assert!(dialer.limits.is_empty());
    assert_eq!(dialer.extra, None);
}

#[test]
fn a_literal_item_infers_and_a_text_item_converts() {
    let dialer = Dialer::builder()
        .port_of(80)
        .port_of(443)
        .tag("blue")
        .tag(String::from("red"))
        .tag("blue")
        .limit(("reads".to_owned(), 8))
        .build()
        .unwrap();
    assert_eq!(dialer.ports, vec![80, 443]);
    assert_eq!(
        dialer.tags,
        BTreeSet::from(["blue".to_owned(), "red".to_owned()])
    );
    assert_eq!(dialer.limits, BTreeMap::from([("reads".to_owned(), 8)]));
}

#[test]
fn an_optional_collection_stays_absent_until_an_item_is_added() {
    let some = Dialer::builder()
        .extra_item("x")
        .extra_item("y")
        .build()
        .unwrap();
    assert_eq!(some.extra, Some(vec!["x".to_owned(), "y".to_owned()]));
    let whole = Dialer::builder()
        .extra(vec!["a".to_owned()])
        .extra_item("b")
        .build()
        .unwrap();
    assert_eq!(whole.extra, Some(vec!["a".to_owned(), "b".to_owned()]));
}

#[test]
fn settings_and_each_calls_mix_in_any_order() {
    let dialer = Dialer::builder()
        .header_pair(pair("a", "1"))
        .fill(coqui_builder::Partial::<Knobs>::new())
        .header_pair(pair("b", "2"))
        .build()
        .unwrap();
    assert_eq!(dialer.headers.len(), 2);
}

/// A collection of a type parameter infers it from the item.
#[derive(Debug, PartialEq)]
struct Bag<C> {
    port: u16,
    items: Vec<C>,
}

#[derive(Builder)]
#[builder(build = Bag<C>, name = "BagBuilder", entry = "new")]
struct BagParts<C> {
    settings: Knobs,
    #[builder(input, each = add)]
    items: Vec<C>,
}

impl<C> From<BagParts<C>> for Bag<C> {
    fn from(parts: BagParts<C>) -> Bag<C> {
        Bag {
            port: parts.settings.port,
            items: parts.items,
        }
    }
}

#[test]
fn an_item_that_is_a_type_parameter_infers_it_without_a_turbofish() {
    let bag = BagBuilder::new().add(1u8).add(2).build().unwrap();
    assert_eq!(
        bag,
        Bag {
            port: 1,
            items: vec![1u8, 2],
        }
    );
}
