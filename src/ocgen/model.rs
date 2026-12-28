//! Lightweight model produced by parsing an OpenAPI document. Only the
//! fields needed to render OpenCollection requests are kept.

/// Non-body parameter location: `path` / `query` / `header`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamLocation {
    Path,
    Query,
    Header,
}

impl ParamLocation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Path => PARAM_LOCATION_PATH,
            Self::Query => PARAM_LOCATION_QUERY,
            Self::Header => PARAM_LOCATION_HEADER,
        }
    }
}

pub const PARAM_LOCATION_PATH: &str = "path";
pub const PARAM_LOCATION_QUERY: &str = "query";
pub const PARAM_LOCATION_HEADER: &str = "header";

/// One non-body parameter (path / query / header).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub location: ParamLocation,
    pub value: String,
    pub disabled: bool,
    pub description: String,
}

/// Form field kind (`text` or `file` for multipart requests).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    File,
}

impl FieldKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => FIELD_KIND_TEXT,
            Self::File => FIELD_KIND_FILE,
        }
    }
}

pub const FIELD_KIND_TEXT: &str = "text";
pub const FIELD_KIND_FILE: &str = "file";

/// Form field (`form-urlencoded` / `multipart-form`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    pub name: String,
    pub value: String,
    pub kind: FieldKind,
}

/// OpenCollection body type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Json,
    Text,
    FormUrlEncoded,
    MultipartForm,
}

impl BodyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => BODY_KIND_JSON,
            Self::Text => BODY_KIND_TEXT,
            Self::FormUrlEncoded => BODY_KIND_FORM_URLENCODED,
            Self::MultipartForm => BODY_KIND_MULTIPART_FORM,
        }
    }
}

pub const BODY_KIND_JSON: &str = "json";
pub const BODY_KIND_TEXT: &str = "text";
pub const BODY_KIND_FORM_URLENCODED: &str = "form-urlencoded";
pub const BODY_KIND_MULTIPART_FORM: &str = "multipart-form";

/// Request body: raw text (JSON / XML / plain) or form fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub kind: BodyKind,
    /// Raw text for non-form bodies.
    pub data: Option<String>,
    /// Fields for form bodies.
    pub fields: Vec<FormField>,
}

/// One API operation parsed from the OpenAPI document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiOp {
    pub operation_id: String,
    /// Upper-cased HTTP method.
    pub method: String,
    pub path: String,
    pub tag: String,
    pub summary: String,
    pub description: String,
    pub deprecated: bool,
    pub params: Vec<Param>,
    pub headers: Vec<Param>,
    pub body: Option<Body>,
    /// OpenAPI `x-java-handler` extension (`FQCN#method`).
    pub handler: Option<String>,
}

/// Parsed OpenAPI document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedApi {
    pub base_url: String,
    pub operations: Vec<ApiOp>,
}
