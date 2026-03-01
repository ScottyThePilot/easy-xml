use crate::{Element, Node};

use std::str::FromStr;
use std::convert::Infallible;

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
pub enum Error {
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
  #[error(transparent)] IncorrectElementsCount(#[from] ErrorIncorrectElementsCount)
}

impl Error {
  pub fn new_missing_element(name: impl Into<Box<str>>) -> Self {
    Error::MissingElement(ErrorMissingElement(name.into()))
  }

  pub fn new_missing_attribute(name: impl Into<Box<str>>) -> Self {
    Error::MissingAttribute(ErrorMissingAttribute(name.into()))
  }
}

impl From<ErrorNodesIntoElementsArray> for Error {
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

#[derive(Debug, Error)]
#[error("failed to parse {content:?}: {error}")]
pub struct ParseError<T: FromStr> {
  pub content: String,
  pub error: T::Err
}

#[derive(Debug, Error)]
pub enum DeserializeError<E> {
  #[error(transparent)]
  Error(Error),
  #[error(transparent)]
  Deserialize(E)
}

impl<E> DeserializeError<E> {
  pub fn into_error(self) -> Error where E: Into<Error> {
    match self {
      Self::Error(error) => error,
      Self::Deserialize(error) => error.into()
    }
  }

  pub fn convert(self) -> E where E: From<Error> {
    match self {
      Self::Error(error) => E::from(error),
      Self::Deserialize(error) => error
    }
  }
}

impl<E> DeserializeError<DeserializeError<E>> {
  pub fn flatten(self) -> DeserializeError<E> {
    match self {
      DeserializeError::Deserialize(error) => match error {
        DeserializeError::Deserialize(error) => DeserializeError::Deserialize(error),
        DeserializeError::Error(error) => DeserializeError::Error(error)
      },
      DeserializeError::Error(error) => DeserializeError::Error(error)
    }
  }
}

impl<E> From<Error> for DeserializeError<E> {
  fn from(value: Error) -> Self {
    DeserializeError::Error(value)
  }
}

impl<E> TryFrom<DeserializeError<E>> for Error {
  type Error = E;

  fn try_from(value: DeserializeError<E>) -> Result<Self, Self::Error> {
    match value {
      DeserializeError::Error(error) => Ok(error),
      DeserializeError::Deserialize(error) => Err(error)
    }
  }
}
