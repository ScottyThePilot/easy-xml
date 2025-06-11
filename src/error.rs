use crate::*;

use thiserror::Error;



#[derive(Debug, Error)]
#[error("unexpected element {:?}, expected text", .0.name)]
pub struct ErrorUnexpectedElementExpectedText(pub Element);

#[derive(Debug, Error)]
#[error("unexpected element {:?}, expected element {:?}", .0.name, .1)]
pub struct ErrorUnexpectedElementExpectedElement(pub Element, pub Box<str>);

#[derive(Debug, Error)]
#[error("unexpected text {:?}, expected element {:?}", .0, .1)]
pub struct ErrorUnexpectedTextExpectedElement(pub String, pub Box<str>);

#[derive(Debug, Error)]
#[error("unexpected text {:?}", .0)]
pub struct ErrorUnexpectedText(pub String);

#[derive(Debug, Error)]
#[error("unexpected duplicate element {:?}", .0.name)]
pub struct ErrorUnexpectedElementDuplicate(pub Element);

#[derive(Debug, Error)]
#[error("unexpected duplicate attribute {:?} {:?}", .0, .1)]
pub struct ErrorUnexpectedAttributeDuplicate(pub Box<str>, pub Box<str>);

#[derive(Debug, Error)]
#[error("missing element {:?}", .0)]
pub struct ErrorMissingElement(pub Box<str>);

#[derive(Debug, Error)]
#[error("missing attribute {:?}", .0)]
pub struct ErrorMissingAttribute(pub Box<str>);

#[derive(Debug, Error)]
#[error("incorrect nodes count: found {}, expected {}", .0.len(), .1)]
pub struct ErrorIncorrectNodesCount(pub Vec<Node>, pub usize);

#[derive(Debug, Error)]
#[error("incorrect elements count: found {}, expected {}", .0.len(), .1)]
pub struct ErrorIncorrectElementsCount(pub Vec<Element>, pub usize);

#[derive(Debug, Error)]
pub enum ErrorNodesIntoElementsArray {
  #[error(transparent)] UnexpectedText(#[from] ErrorUnexpectedText),
  #[error(transparent)] IncorrectElementsCount(#[from] ErrorIncorrectElementsCount)
}

#[non_exhaustive]
#[derive(Debug, Error)]
pub enum Error<U = Infallible> {
  #[error(transparent)] QuickXmlError(#[from] quick_xml::Error),
  #[error(transparent)] UnexpectedElementExpectedText(#[from] ErrorUnexpectedElementExpectedText),
  #[error(transparent)] UnexpectedElementExpectedElement(#[from] ErrorUnexpectedElementExpectedElement),
  #[error(transparent)] UnexpectedTextExpectedElement(#[from] ErrorUnexpectedTextExpectedElement),
  #[error(transparent)] UnexpectedText(#[from] ErrorUnexpectedText),
  #[error(transparent)] UnexpectedElementDuplicate(#[from] ErrorUnexpectedElementDuplicate),
  #[error(transparent)] UnexpectedAttributeDuplicate(#[from] ErrorUnexpectedAttributeDuplicate),
  #[error(transparent)] MissingElement(#[from] ErrorMissingElement),
  #[error(transparent)] MissingAttribute(#[from] ErrorMissingAttribute),
  #[error(transparent)] IncorrectNodesCount(#[from] ErrorIncorrectNodesCount),
  #[error(transparent)] IncorrectElementsCount(#[from] ErrorIncorrectElementsCount),
  #[error("failed to parse {1:?}: {0}")] ParseError(U, String),
  #[error(transparent)] DeserializeError(U)
}

impl<U> Error<U> {
  pub fn map<F, V>(self, f: F) -> Error<V> where F: FnOnce(U) -> V {
    match self {
      Self::QuickXmlError(error) => Error::QuickXmlError(error),
      Self::UnexpectedElementExpectedText(error) => Error::UnexpectedElementExpectedText(error),
      Self::UnexpectedElementExpectedElement(error) => Error::UnexpectedElementExpectedElement(error),
      Self::UnexpectedTextExpectedElement(error) => Error::UnexpectedTextExpectedElement(error),
      Self::UnexpectedText(error) => Error::UnexpectedText(error),
      Self::UnexpectedElementDuplicate(error) => Error::UnexpectedElementDuplicate(error),
      Self::UnexpectedAttributeDuplicate(error) => Error::UnexpectedAttributeDuplicate(error),
      Self::MissingElement(error) => Error::MissingElement(error),
      Self::MissingAttribute(error) => Error::MissingAttribute(error),
      Self::IncorrectNodesCount(error) => Error::IncorrectNodesCount(error),
      Self::IncorrectElementsCount(error) => Error::IncorrectElementsCount(error),
      Self::ParseError(error, message) => Error::ParseError(f(error), message),
      Self::DeserializeError(error) => Error::DeserializeError(f(error)),
    }
  }

  pub fn convert<V>(self) -> Error<V> where U: Into<V> {
    self.map(Into::into)
  }
}

impl<U> From<ErrorNodesIntoElementsArray> for Error<U> {
  fn from(value: ErrorNodesIntoElementsArray) -> Self {
    match value {
      ErrorNodesIntoElementsArray::UnexpectedText(error) => error.into(),
      ErrorNodesIntoElementsArray::IncorrectElementsCount(error) => error.into()
    }
  }
}

impl From<quick_xml::events::attributes::AttrError> for Error {
  fn from(error: quick_xml::events::attributes::AttrError) -> Self {
    Error::QuickXmlError(error.into())
  }
}
