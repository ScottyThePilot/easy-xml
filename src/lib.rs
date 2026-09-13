//! XML Parser/Encoder wrapper and deserialization/serialization framework.

pub mod error;

#[cfg(feature = "uuid")]
pub extern crate uuid;

use crate::error::*;

use quick_xml::reader::Reader;
use quick_xml::writer::Writer;
use quick_xml::encoding::Decoder;
use quick_xml::escape::unescape;
use quick_xml::name::QName;
use quick_xml::events::{Event, BytesStart, BytesEnd, BytesText, BytesDecl};
use quick_xml::events::attributes::{Attribute, Attributes as AttributesIter};

use std::convert::Infallible;
use std::io::{BufRead, Write};
use std::ops::{Deref, DerefMut};
use std::str::FromStr;



#[macro_export]
macro_rules! attributes {
  ($($name:literal = $value:expr),* $(,)?) => {
    $crate::Attributes::from_iter([
      $((std::boxed::Box::<str>::from($name), std::boxed::Box::<str>::from($value))),*
    ])
  };
}

pub trait DeserializeNodes: Sized {
  type Error;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error>;
}

pub trait DeserializeElement: Sized {
  type Error;

  fn deserialize_element(element: Element) -> Result<Self, Self::Error>;
}

impl DeserializeNodes for Nodes {
  type Error = Infallible;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    Ok(nodes)
  }
}

impl DeserializeElement for Element {
  type Error = Infallible;

  fn deserialize_element(element: Element) -> Result<Self, Self::Error> {
    Ok(element)
  }
}

impl DeserializeNodes for String {
  type Error = Error;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    nodes.try_into_text().map_err(ErrorUnexpectedElementExpectedText).map_err(Error::from)
  }
}

impl DeserializeNodes for Box<str> {
  type Error = Error;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    String::deserialize_nodes(nodes).map(String::into_boxed_str)
  }
}

impl<T> DeserializeNodes for Vec<T> where T: DeserializeElement {
  type Error = DeserializeError<T::Error>;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    nodes.into_iter_unfiltered()
      .filter_map(Node::into_element_ignore_whitespace)
      .map(|r| r.map_err(ErrorUnexpectedText).map_err(|error| DeserializeError::from(Error::from(error))))
      .map(|r| r.and_then(|r| T::deserialize_element(r).map_err(DeserializeError::Deserialize)))
      .collect()
  }
}

impl<T, const N: usize> DeserializeNodes for [T; N] where T: DeserializeElement {
  type Error = DeserializeError<T::Error>;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    let elements = nodes.try_into_elements_array::<N>()
      .map_err(|error| DeserializeError::from(Error::from(error)))?;
    let elements = elements.into_iter()
      .map(|v| T::deserialize_element(v).map_err(DeserializeError::Deserialize))
      .collect::<Result<Vec<T>, DeserializeError<T::Error>>>()?;
    Ok(elements.try_into().ok().expect("infallible"))
  }
}

impl<T> DeserializeNodes for Box<T> where T: DeserializeNodes {
  type Error = T::Error;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    T::deserialize_nodes(nodes).map(Box::new)
  }
}

impl<T> DeserializeElement for Box<T> where T: DeserializeElement {
  type Error = T::Error;

  fn deserialize_element(element: Element) -> Result<Self, Self::Error> {
    T::deserialize_element(element).map(Box::new)
  }
}



pub trait SerializeNodes: Sized {
  type Error;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error>;
}

pub trait SerializeElement: Sized {
  type Error;

  fn serialize_element(self) -> Result<Element, Self::Error>;
}

impl SerializeNodes for Nodes {
  type Error = Infallible;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    Ok(self)
  }
}

impl SerializeElement for Element {
  type Error = Infallible;

  fn serialize_element(self) -> Result<Element, Self::Error> {
    Ok(self)
  }
}

impl SerializeNodes for String {
  type Error = Infallible;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    Ok(Nodes::new_text(self))
  }
}

impl SerializeNodes for Box<str> {
  type Error = Infallible;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    Ok(Nodes::new_text(self))
  }
}

impl<T> SerializeNodes for Vec<T> where T: SerializeElement {
  type Error = T::Error;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    self.into_iter().map(T::serialize_element).collect()
  }
}

impl<T, const N: usize> SerializeNodes for [T; N] where T: SerializeElement {
  type Error = T::Error;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    self.into_iter().map(T::serialize_element).collect()
  }
}

impl<T> SerializeNodes for Box<T> where T: SerializeNodes {
  type Error = T::Error;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    (*self).serialize_nodes()
  }
}

impl<T> SerializeElement for Box<T> where T: SerializeElement {
  type Error = T::Error;

  fn serialize_element(self) -> Result<Element, Self::Error> {
    (*self).serialize_element()
  }
}



pub fn serialize_nodes_display<T: ToString>(value: &T) -> Nodes {
  Nodes::new_text(value.to_string())
}

pub fn deserialize_nodes_parse<T: FromStr>(nodes: Nodes) -> Result<T, DeserializeError<ParseError<T>>> {
  nodes.try_into_text()
    .map_err(|error| Error::from(ErrorUnexpectedElementExpectedText(error)).into())
    .and_then(|content| {
      content.parse().map_err(|error| {
        DeserializeError::Deserialize(ParseError { content, error })
      })
    })
}

#[macro_export]
macro_rules! impl_deserialize_nodes_parse {
  ($($Type:ty),* $(,)?) => {
    $(impl $crate::DeserializeNodes for $Type {
      type Error = $crate::error::DeserializeError<$crate::error::ParseError<$Type>>;

      #[inline]
      fn deserialize_nodes(nodes: $crate::Nodes) -> std::result::Result<Self, Self::Error> {
        $crate::deserialize_nodes_parse(nodes)
      }
    })*
  };
}

impl_deserialize_nodes_parse! {
  bool, char,
  f32, f64,
  i8, i16, i32, i64, i128, isize,
  u8, u16, u32, u64, u128, usize,
  std::num::NonZeroI8,
  std::num::NonZeroI16,
  std::num::NonZeroI32,
  std::num::NonZeroI64,
  std::num::NonZeroI128,
  std::num::NonZeroIsize,
  std::num::NonZeroU8,
  std::num::NonZeroU16,
  std::num::NonZeroU32,
  std::num::NonZeroU64,
  std::num::NonZeroU128,
  std::num::NonZeroUsize,
  std::net::IpAddr,
  std::net::Ipv4Addr,
  std::net::Ipv6Addr,
  std::net::SocketAddr,
  std::net::SocketAddrV4,
  std::net::SocketAddrV6
}

#[cfg(feature = "uuid")]
impl_deserialize_nodes_parse! {
  uuid::Uuid
}

#[macro_export]
macro_rules! impl_serialize_nodes_display {
  ($($Type:ty),* $(,)?) => {
    $(impl $crate::SerializeNodes for $Type {
      type Error = std::convert::Infallible;

      fn serialize_nodes(self) -> std::result::Result<$crate::Nodes, Self::Error> {
        std::result::Result::Ok($crate::serialize_nodes_display(&self))
      }
    })*
  };
}

impl_serialize_nodes_display! {
  bool, char,
  f32, f64,
  i8, i16, i32, i64, i128, isize,
  u8, u16, u32, u64, u128, usize,
  std::num::NonZeroI8,
  std::num::NonZeroI16,
  std::num::NonZeroI32,
  std::num::NonZeroI64,
  std::num::NonZeroI128,
  std::num::NonZeroIsize,
  std::num::NonZeroU8,
  std::num::NonZeroU16,
  std::num::NonZeroU32,
  std::num::NonZeroU64,
  std::num::NonZeroU128,
  std::num::NonZeroUsize,
  std::net::IpAddr,
  std::net::Ipv4Addr,
  std::net::Ipv6Addr,
  std::net::SocketAddr,
  std::net::SocketAddrV4,
  std::net::SocketAddrV6
}

#[cfg(feature = "uuid")]
impl SerializeNodes for uuid::Uuid {
  type Error = Infallible;

  fn serialize_nodes(self) -> Result<Nodes, Self::Error> {
    Ok(Nodes::new_text(self.hyphenated().to_string()))
  }
}



#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Root<T> {
  pub element: T
}

impl<T> DeserializeNodes for Root<T>
where T: DeserializeElement, Error: Into<T::Error> {
  type Error = T::Error;

  fn deserialize_nodes(nodes: Nodes) -> Result<Self, Self::Error> {
    nodes.try_into_one_element()
      .map_err(Error::from)
      .map_err(Error::into)
      .and_then(T::deserialize_element)
      .map(|element| Root { element })
  }
}



pub fn serialize_named_elements<I, T>(iterator: I, name: &str) -> Result<Nodes, T::Error>
where I: IntoIterator<Item = T>, T: SerializeNodes {
  iterator.into_iter()
    .map(|member| Ok(Element::new(name, member.serialize_nodes()?)))
    .collect::<Result<Nodes, T::Error>>()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
  Text(String),
  Element(Element)
}

impl Node {
  pub fn into_text(self) -> Result<String, Element> {
    match self {
      Node::Text(content) => Ok(content),
      Node::Element(element) => Err(element)
    }
  }

  pub fn into_element(self) -> Result<Element, String> {
    match self {
      Node::Text(content) => Err(content),
      Node::Element(element) => Ok(element)
    }
  }

  fn into_element_ignore_whitespace(self) -> Option<Result<Element, String>> {
    match self {
      Node::Text(content) if is_whitespace(&content) => None,
      Node::Text(content) => Some(Err(content)),
      Node::Element(element) => Some(Ok(element))
    }
  }

  pub fn is_whitespace(&self) -> bool {
    matches!(self, Node::Text(content) if is_whitespace(content))
  }
}

impl From<Element> for Node {
  fn from(value: Element) -> Self {
    Node::Element(value)
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
  pub name: String,
  pub attributes: Attributes,
  pub children: Nodes
}

impl Element {
  pub fn new(name: impl Into<String>, children: impl Into<Nodes>) -> Self {
    Element { name: name.into(), attributes: Attributes::new(), children: children.into() }
  }

  pub fn with_attributes(name: impl Into<String>, attributes: Attributes, children: impl Into<Nodes>) -> Self {
    Element { name: name.into(), attributes, children: children.into() }
  }

  #[inline]
  pub fn deserialize<T: DeserializeElement>(self) -> Result<T, T::Error> {
    T::deserialize_element(self)
  }

  pub fn expect_named(&self, name: &str) -> Result<(), ErrorUnexpectedElementExpectedElement> {
    if self.name != name { Err(ErrorUnexpectedElementExpectedElement(self.clone(), name.into())) } else { Ok(()) }
  }
}

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nodes {
  pub nodes: Vec<Node>
}

impl Nodes {
  pub fn new() -> Self {
    Nodes::default()
  }

  pub fn new_text(text: impl Into<String>) -> Self {
    Nodes { nodes: vec![Node::Text(text.into())] }
  }

  pub fn new_one(node: impl Into<Node>) -> Self {
    Nodes { nodes: vec![node.into()] }
  }

  #[inline]
  pub fn deserialize<T: DeserializeNodes>(self) -> Result<T, T::Error> {
    T::deserialize_nodes(self)
  }

  pub fn deserialize_named_elements<T, C>(self, name: &str) -> Result<C, DeserializeError<T::Error>>
  where T: DeserializeNodes, C: FromIterator<T> {
    self.into_iter_unfiltered()
      .filter_map(Node::into_element_ignore_whitespace)
      .map(|element| {
        let element = element
          .map_err(ErrorUnexpectedText)
          .map_err(Error::from)?;
        element.expect_named(name)
          .map_err(Error::from)?;
        element.children.deserialize::<T>()
          .map_err(DeserializeError::Deserialize)
      })
      .collect()
  }

  /// If all of these nodes are text nodes, returns a string with their contents,
  /// otherwise returns the first non-text node (element) that was found.
  /// If there are no nodes, an empty string is returned.
  pub fn try_into_text(self) -> Result<String, Element> {
    match <[Node; 1]>::try_from(self.nodes) {
      Ok([node]) => node.into_text(),
      Err(nodes) => {
        let mut out = String::new();
        for node in nodes {
          let text = node.into_text()?;
          out.push_str(&text);
        };

        Ok(out)
      }
    }
  }

  /// Attempts to resolve this nodes list as `N` nodes, ignoring any whitespace nodes if present.
  pub fn try_into_nodes_array<const N: usize>(self) -> Result<[Node; N], ErrorIncorrectNodesCount> {
    <[Node; N]>::try_from(self.into_iter().collect::<Vec<Node>>())
      .map_err(|nodes| ErrorIncorrectNodesCount(nodes, N))
  }

  /// Attempts to resolve this nodes list as a list of element nodes.
  /// If any non-whitespace text nodes are encountered, they will be returned as an error.
  pub fn try_into_elements_vec(self) -> Result<Vec<Element>, ErrorUnexpectedText> {
    self.into_iter_unfiltered()
      .filter_map(Node::into_element_ignore_whitespace)
      .collect::<Result<Vec<Element>, String>>()
      .map_err(ErrorUnexpectedText)
  }

  /// Attempts to resolve this nodes list as `N` element nodes.
  /// If any non-whitespace text nodes are encountered, they will be returned as an error.
  pub fn try_into_elements_array<const N: usize>(self) -> Result<[Element; N], ErrorNodesIntoElementsArray> {
    <[Element; N]>::try_from(self.try_into_elements_vec()?)
      .map_err(|elements| ErrorIncorrectElementsCount(elements, N).into())
  }

  /// Attempts to resolve this nodes list as one node, ignoring any whitespace nodes if present.
  pub fn try_into_one_node(self) -> Result<Node, ErrorIncorrectNodesCount> {
    self.try_into_nodes_array::<1>().map(|[node]| node)
  }

  /// Attempts to resolve this nodes list as one element node.
  /// If any non-whitespace text nodes are encountered, they will be returned as an error.
  pub fn try_into_one_element(self) -> Result<Element, ErrorNodesIntoElementsArray> {
    self.try_into_elements_array::<1>().map(|[element]| element)
  }

  /// Searches this nodes list for the given element names, returning a list of elements associated with those names.
  pub fn find_elements<const N: usize>(self, names: [&str; N]) -> Result<[Option<Element>; N], ErrorUnexpectedElementDuplicate> {
    let mut elements: [_; N] = std::array::from_fn(|_| None);
    for node in self.into_iter_unfiltered() {
      let Node::Element(element) = node else { continue };
      let Some(i) = names.iter().position(|&n| n == element.name) else { continue };
      if let Some(element) = elements[i].replace(element) {
        return Err(ErrorUnexpectedElementDuplicate(element));
      };
    };

    Ok(elements)
  }

  #[inline]
  pub fn iter(&self) -> IterNodes<'_> {
    self.into_iter()
  }

  #[inline]
  pub fn iter_mut(&mut self) -> IterNodesMut<'_> {
    self.into_iter()
  }

  #[inline]
  pub fn into_iter_unfiltered(self) -> IntoIterNodesUnfiltered {
    self.nodes.into_iter()
  }

  #[inline]
  pub fn iter_unfiltered(&self) -> IterNodesUnfiltered<'_> {
    self.nodes.iter()
  }

  #[inline]
  pub fn iter_mut_unfiltered(&mut self) -> IterNodesMutUnfiltered<'_> {
    self.nodes.iter_mut()
  }
}

impl Default for Nodes {
  fn default() -> Self {
    Nodes { nodes: Vec::new() }
  }
}

impl IntoIterator for Nodes {
  type Item = Node;
  type IntoIter = IntoIterNodes;

  fn into_iter(self) -> Self::IntoIter {
    IntoIterNodes { iter: self.into_iter_unfiltered() }
  }
}

impl<'a> IntoIterator for &'a Nodes {
  type Item = &'a Node;
  type IntoIter = IterNodes<'a>;

  fn into_iter(self) -> Self::IntoIter {
    IterNodes { iter: self.iter_unfiltered() }
  }
}

impl<'a> IntoIterator for &'a mut Nodes {
  type Item = &'a mut Node;
  type IntoIter = IterNodesMut<'a>;

  fn into_iter(self) -> Self::IntoIter {
    IterNodesMut { iter: self.iter_mut_unfiltered() }
  }
}

macro_rules! impl_iter_functions_filter {
  (Iterator, $field:ident, $predicate:expr) => (
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
      self.$field.find($predicate)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
      let (_, upper) = self.$field.size_hint();
      (0, upper)
    }

    #[inline]
    fn fold<A, F>(self, init: A, f: F) -> A
    where F: FnMut(A, Self::Item) -> A {
      self.$field.filter($predicate).fold(init, f)
    }
  );
  (DoubleEndedIterator, $field:ident, $predicate:expr) => (
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
      self.$field.rfind($predicate)
    }

    #[inline]
    fn rfold<A, F>(self, init: A, f: F) -> A
    where F: FnMut(A, Self::Item) -> A {
      self.$field.filter($predicate).rfold(init, f)
    }
  );
}

pub type IntoIterNodesUnfiltered = <Vec<Node> as IntoIterator>::IntoIter;
pub type IterNodesUnfiltered<'a> = <&'a [Node] as IntoIterator>::IntoIter;
pub type IterNodesMutUnfiltered<'a> = <&'a mut [Node] as IntoIterator>::IntoIter;

#[derive(Debug, Clone)]
pub struct IntoIterNodes {
  iter: IntoIterNodesUnfiltered
}

impl IntoIterNodes {
  pub fn into_unfiltered(self) -> IntoIterNodesUnfiltered {
    self.iter
  }
}

impl Iterator for IntoIterNodes {
  type Item = Node;

  impl_iter_functions_filter!(Iterator, iter, |node| !node.is_whitespace());
}

impl DoubleEndedIterator for IntoIterNodes {
  impl_iter_functions_filter!(DoubleEndedIterator, iter, |node| !node.is_whitespace());
}

#[derive(Debug, Clone)]
pub struct IterNodes<'a> {
  iter: IterNodesUnfiltered<'a>
}

impl<'a> IterNodes<'a> {
  pub fn into_unfiltered(self) -> IterNodesUnfiltered<'a> {
    self.iter
  }
}

impl<'a> Iterator for IterNodes<'a> {
  type Item = &'a Node;

  impl_iter_functions_filter!(Iterator, iter, |node| !node.is_whitespace());
}

impl<'a> DoubleEndedIterator for IterNodes<'a> {
  impl_iter_functions_filter!(DoubleEndedIterator, iter, |node| !node.is_whitespace());
}

#[derive(Debug)]
pub struct IterNodesMut<'a> {
  iter: IterNodesMutUnfiltered<'a>
}

impl<'a> IterNodesMut<'a> {
  pub fn into_unfiltered(self) -> IterNodesMutUnfiltered<'a> {
    self.iter
  }
}

impl<'a> Iterator for IterNodesMut<'a> {
  type Item = &'a mut Node;

  impl_iter_functions_filter!(Iterator, iter, |node| !node.is_whitespace());
}

impl<'a> DoubleEndedIterator for IterNodesMut<'a> {
  impl_iter_functions_filter!(DoubleEndedIterator, iter, |node| !node.is_whitespace());
}

impl FromIterator<Element> for Nodes {
  fn from_iter<T: IntoIterator<Item = Element>>(iter: T) -> Self {
    iter.into_iter().map(Node::from).collect()
  }
}

impl FromIterator<Node> for Nodes {
  fn from_iter<T: IntoIterator<Item = Node>>(iter: T) -> Self {
    Nodes { nodes: iter.into_iter().collect() }
  }
}

impl<const N: usize> From<[Node; N]> for Nodes {
  fn from(value: [Node; N]) -> Self {
    value.into_iter().collect()
  }
}

impl From<Vec<Node>> for Nodes {
  fn from(nodes: Vec<Node>) -> Self {
    Nodes { nodes }
  }
}

impl From<Nodes> for Vec<Node> {
  fn from(value: Nodes) -> Self {
    value.nodes
  }
}

impl Deref for Nodes {
  type Target = [Node];

  fn deref(&self) -> &Self::Target {
    self.nodes.as_ref()
  }
}

impl DerefMut for Nodes {
  fn deref_mut(&mut self) -> &mut Self::Target {
    self.nodes.as_mut()
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attributes {
  pub list: Vec<(String, String)>
}

impl Attributes {
  pub fn new() -> Self {
    Attributes::default()
  }

  pub fn find_attributes<const N: usize>(self, names: [&str; N]) -> Result<[Option<String>; N], ErrorUnexpectedAttributeDuplicate> {
    let mut attributes: [_; N] = std::array::from_fn(|_| None);
    for (name, value) in self.list.into_iter() {
      let Some(i) = names.iter().position(|&n| n == name) else { continue };
      if let Some(value) = attributes[i].replace(value) {
        return Err(ErrorUnexpectedAttributeDuplicate(name, value));
      };
    };

    Ok(attributes)
  }
}

impl Default for Attributes {
  fn default() -> Self {
    Attributes { list: Vec::new() }
  }
}

impl<const N: usize> From<[(String, String); N]> for Attributes {
  fn from(value: [(String, String); N]) -> Self {
    Attributes { list: Vec::from(value) }
  }
}

impl From<Vec<(String, String)>> for Attributes {
  fn from(value: Vec<(String, String)>) -> Self {
    Attributes { list: value }
  }
}

impl From<Attributes> for Vec<(String, String)> {
  fn from(value: Attributes) -> Self {
    value.list
  }
}

impl FromIterator<(String, String)> for Attributes {
  fn from_iter<T: IntoIterator<Item = (String, String)>>(iter: T) -> Self {
    Attributes { list: iter.into_iter().collect() }
  }
}

impl Deref for Attributes {
  type Target = [(String, String)];

  fn deref(&self) -> &Self::Target {
    &self.list
  }
}

impl DerefMut for Attributes {
  fn deref_mut(&mut self) -> &mut Self::Target {
    &mut self.list
  }
}



pub fn assert_roundtrip_nodes<T>(value: &T)
where
  T: DeserializeNodes + SerializeNodes + PartialEq + Clone + std::fmt::Debug,
  <T as DeserializeNodes>::Error: std::fmt::Debug,
  <T as SerializeNodes>::Error: std::fmt::Debug,
{
  let nodes = value.clone().serialize_nodes().expect("failed to round-trip");
  let value2 = nodes.deserialize::<T>().expect("failed to round-trip");
  assert_eq!(value, &value2, "failed to round-trip: values not equal");
}

pub fn assert_roundtrip_element<T>(value: &T)
where
  T: DeserializeElement + SerializeElement + PartialEq + Clone + std::fmt::Debug,
  <T as DeserializeElement>::Error: std::fmt::Debug,
  <T as SerializeElement>::Error: std::fmt::Debug,
{
  let element = value.clone().serialize_element().expect("failed to round-trip");
  let value2 = element.deserialize::<T>().expect("failed to round-trip");
  assert_eq!(value, &value2, "failed to round-trip: values not equal");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
  pub version: &'static str,
  pub encoding: Option<&'static str>,
  pub standalone: Option<&'static str>
}

impl Version {
  pub const VERSION_1_0: Self = Version {
    version: "1.0",
    encoding: None,
    standalone: None
  };
}

impl Default for Version {
  fn default() -> Self {
    Self::VERSION_1_0
  }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum IndentChar {
  #[default] Space, Tab
}

impl IndentChar {
  pub const fn to_str(self) -> &'static str {
    match self {
      Self::Space => " ",
      Self::Tab => "\t"
    }
  }

  pub const fn to_char(self) -> char {
    match self {
      Self::Space => ' ',
      Self::Tab => '\t'
    }
  }

  pub const fn to_u8(self) -> u8 {
    match self {
      Self::Space => b' ',
      Self::Tab => b'\t'
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indent {
  pub indent_char: IndentChar,
  pub indent_size: usize
}

impl Default for Indent {
  fn default() -> Self {
    // And so the indentation wars raged on...
    Indent {
      indent_char: IndentChar::default(),
      indent_size: 2
    }
  }
}

pub fn write_nodes<W: Write>(writer: W, nodes: &Nodes, indent: Option<Indent>, version: Option<Version>) -> Result<(), quick_xml::Error> {
  let mut writer = if let Some(i) = indent {
    Writer::new_with_indent(writer, i.indent_char.to_u8(), i.indent_size)
  } else {
    Writer::new(writer)
  };

  if let Some(Version { version, encoding, standalone }) = version {
    writer.write_event(Event::Decl(BytesDecl::new(version, encoding, standalone)))?;
  };

  push_nodes_recursive(&mut writer, nodes)?;

  Ok(())
}

fn push_nodes_recursive<W: Write>(writer: &mut Writer<W>, nodes: &Nodes) -> Result<(), quick_xml::Error> {
  for node in nodes.iter_unfiltered() {
    match node {
      Node::Element(element) => {
        push_element_recursive(writer, element)?;
      },
      Node::Text(text) => {
        writer.write_event(Event::Text(BytesText::new(text)))?;
      }
    };
  };

  Ok(())
}

fn push_element_recursive<W: Write>(writer: &mut Writer<W>, element: &Element) -> Result<(), quick_xml::Error> {
  let attributes = element.attributes.iter().map(|(k, v)| Attribute::from((&**k, &**v)));
  let event_start = BytesStart::new(&*element.name).with_attributes(attributes);
  let event_end = BytesEnd::new(&*element.name);
  if element.children.is_empty() {
    writer.write_event(Event::Empty(event_start))?;
  } else {
    writer.write_event(Event::Start(event_start))?;
    push_nodes_recursive(writer, &element.children)?;
    writer.write_event(Event::End(event_end))?;
  };

  Ok(())
}

pub fn read_nodes<R: BufRead>(reader: R) -> Result<Nodes, Error> {
  pull_nodes_recursive(&mut Reader::from_reader(reader), &mut Vec::new()).map_err(From::from)
}

fn pull_nodes_recursive<R: BufRead>(reader: &mut Reader<R>, buf: &mut Vec<u8>) -> Result<Nodes, quick_xml::Error> {
  let mut nodes = Vec::new();
  loop {
    match reader.read_event_into(buf)? {
      Event::Start(event) => {
        let name = resolve_name(event.name(), reader.decoder())?;
        let attributes = resolve_attributes(event.attributes(), reader.decoder())?;
        let children = pull_nodes_recursive(reader, buf)?;
        nodes.push(Node::Element(Element::with_attributes(name, attributes, children)));
      },
      Event::End(..) => break,
      Event::Empty(event) => {
        let name = resolve_name(event.name(), reader.decoder())?;
        let attributes = resolve_attributes(event.attributes(), reader.decoder())?;
        nodes.push(Node::Element(Element::with_attributes(name, attributes, Nodes::default())));
      },
      Event::Text(mut event) => {
        event.inplace_trim_start();
        event.inplace_trim_end();
        let text = event.unescape()?.into_owned();
        nodes.push(Node::Text(text));
      },
      Event::CData(event) => {
        let content = reader.decoder().decode(event.into_inner().as_ref())?.into_owned();
        nodes.push(Node::Text(content));
      },
      // Ignored
      Event::Comment(..) => (),
      // Deserializing XML declarations, Processing Instructions, and DTDs are unsupported
      Event::Decl(..) | Event::PI(..) | Event::DocType(..) => (),
      Event::Eof => break
    };
  };

  Ok(Nodes::from(nodes))
}

fn resolve_name(name: QName, decoder: Decoder) -> Result<String, quick_xml::Error> {
  decoder.decode(name.into_inner())
    .map(|name| name.into_owned())
    .map_err(quick_xml::Error::Encoding)
}

fn resolve_attributes(attributes: AttributesIter, decoder: Decoder) -> Result<Attributes, quick_xml::Error> {
  attributes.map(|result| result.map_err(quick_xml::Error::from))
    .map(|result| result.and_then(|attr| resolve_attribute(attr, decoder)))
    .collect::<Result<Attributes, quick_xml::Error>>()
}

fn resolve_attribute(attribute: Attribute, decoder: Decoder) -> Result<(String, String), quick_xml::Error> {
  let key = resolve_name(attribute.key, decoder)?;
  let value_decoded = decoder.decode(attribute.value.as_ref())?;
  let value = unescape(value_decoded.as_ref())?;
  Ok((key, value.into_owned()))
}

fn is_whitespace(s: &str) -> bool {
  s.chars().all(|c| c.is_whitespace())
}
