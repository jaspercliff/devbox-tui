//! Parse the JSON returned by springdoc `/v3/api-docs` into the lightweight
//! model used to render OpenCollection requests.

use std::collections::HashMap;

use anyhow::{Result, anyhow, bail};

use super::{
    json::Json,
    model::{ApiOp, Body, BodyKind, FieldKind, FormField, Param, ParamLocation, ParsedApi},
};

// --- document structure ---
const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];
const METHODS_WITHOUT_BODY: &[&str] = &["get", "head"];
const DEFAULT_TAG: &str = "default";
const DEFAULT_LOCATION: &str = "query";
const EXT_JAVA_HANDLER: &str = "x-java-handler";
const MAX_SCHEMA_DEPTH: u32 = 5;
const MSG_ROOT_NOT_OBJECT: &str = "OpenAPI document root is not a JSON object";
const MSG_INVALID_JSON: &str = "Invalid OpenAPI JSON: ";

// --- JSON keys ---
const KEY_PATHS: &str = "paths";
const KEY_COMPONENTS: &str = "components";
const KEY_PARAMETERS: &str = "parameters";
const KEY_REQUEST_BODIES: &str = "requestBodies";
const KEY_SCHEMAS: &str = "schemas";
const KEY_REQUEST_BODY: &str = "requestBody";
const KEY_NAME: &str = "name";
const KEY_IN: &str = "in";
const KEY_REQUIRED: &str = "required";
const KEY_SCHEMA: &str = "schema";
const KEY_DESCRIPTION: &str = "description";
const KEY_EXAMPLE: &str = "example";
const KEY_DEFAULT: &str = "default";
const KEY_ENUM: &str = "enum";
const KEY_REF: &str = "$ref";
const KEY_CONTENT: &str = "content";
const KEY_EXAMPLES: &str = "examples";
const KEY_VALUE: &str = "value";
const KEY_SUMMARY: &str = "summary";
const KEY_DEPRECATED: &str = "deprecated";
const KEY_TAGS: &str = "tags";
const KEY_OPERATION_ID: &str = "operationId";
const KEY_ONE_OF: &str = "oneOf";
const KEY_ANY_OF: &str = "anyOf";
const KEY_ALL_OF: &str = "allOf";
const KEY_PROPERTIES: &str = "properties";
const KEY_ITEMS: &str = "items";
const KEY_TYPE: &str = "type";
const KEY_FORMAT: &str = "format";
const KEY_SERVERS: &str = "servers";
const KEY_URL: &str = "url";
const KEY_VARIABLES: &str = "variables";
const KEY_CONTENT_MEDIA_TYPE: &str = "contentMediaType";

// --- parameter locations ---
const IN_PATH: &str = "path";
const IN_QUERY: &str = "query";
const IN_HEADER: &str = "header";

// --- media types ---
const MEDIA_JSON: &str = "json";
const MEDIA_FORM_URLENCODED: &str = "application/x-www-form-urlencoded";
const MEDIA_MULTIPART_PREFIX: &str = "multipart/";
const MEDIA_MULTIPART_FORM: &str = "multipart/form-data";

// --- schema types and formats ---
const TYPE_OBJECT: &str = "object";
const TYPE_ARRAY: &str = "array";
const TYPE_INTEGER: &str = "integer";
const TYPE_NUMBER: &str = "number";
const TYPE_BOOLEAN: &str = "boolean";
const TYPE_STRING: &str = "string";
const TYPE_NULL: &str = "null";
const FORMAT_BINARY: &str = "binary";
const FORMAT_EMAIL: &str = "email";
const FORMAT_DATE_TIME: &str = "date-time";
const FORMAT_DATE: &str = "date";
const FORMAT_URI: &str = "uri";
const FORMAT_URL: &str = "url";

// --- placeholder values ---
const PLACEHOLDER_EMPTY: &str = "";
const PLACEHOLDER_ZERO: &str = "0";
const PLACEHOLDER_FALSE: &str = "false";
const PLACEHOLDER_ARRAY: &str = "[]";
const PLACEHOLDER_OBJECT: &str = "{}";
const PLACEHOLDER_EMAIL: &str = "demo@example.com";
const PLACEHOLDER_DATE_TIME: &str = "2026-01-01T00:00:00Z";
const PLACEHOLDER_DATE: &str = "2026-01-01";
const PLACEHOLDER_URI: &str = "https://example.com";
const PATH_PARAM_FALLBACK: &str = "1";
const PATH_PARAM_BAD_ZERO: &str = "0";
const FILE_FIELD_PREFIX: &str = "./";
const FILE_FIELD_SUFFIX: &str = ".bin";
const FALLBACK_OPERATION_SUFFIX: &str = "root";
const OPERATION_ID_FALLBACK_SEPARATOR: &str = "_";

type Refs<'a> = HashMap<&'a str, &'a Json>;

/// Parse a springdoc OpenAPI JSON document.
pub fn parse(json: &str) -> Result<ParsedApi> {
    let root: Json =
        serde_json::from_str(json).map_err(|err| anyhow!("{}{err}", MSG_INVALID_JSON))?;
    if !root.is_object() {
        bail!(MSG_ROOT_NOT_OBJECT);
    }
    let components = root.get(KEY_COMPONENTS).and_then(Json::object_entries);
    let parser = Parser {
        parameter_refs: ref_index(
            components.and_then(|node| Json::object_get(node, KEY_PARAMETERS)),
        ),
        request_body_refs: ref_index(
            components.and_then(|node| Json::object_get(node, KEY_REQUEST_BODIES)),
        ),
        schema_refs: ref_index(components.and_then(|node| Json::object_get(node, KEY_SCHEMAS))),
    };

    let mut operations = Vec::new();
    if let Some(paths) = root.get(KEY_PATHS).and_then(Json::object_entries) {
        for (path, path_item) in paths {
            let Some(path_obj) = path_item.object_entries() else {
                continue;
            };
            let path_params = parameter_list(
                Json::object_get(path_obj, KEY_PARAMETERS),
                &parser.parameter_refs,
            );
            for method in METHODS {
                let Some(operation) = Json::object_get(path_obj, method) else {
                    continue;
                };
                if !operation.is_object() {
                    continue;
                }
                operations.push(parser.parse_operation(path, method, operation, &path_params));
            }
        }
    }
    Ok(ParsedApi {
        base_url: first_server(&root),
        operations,
    })
}

struct Parser<'a> {
    parameter_refs: Refs<'a>,
    request_body_refs: Refs<'a>,
    schema_refs: Refs<'a>,
}

impl<'a> Parser<'a> {
    fn parse_operation(
        &self,
        path: &str,
        method: &str,
        operation: &'a Json,
        path_level_params: &[&'a Json],
    ) -> ApiOp {
        let mut all_params = path_level_params.to_vec();
        all_params.extend(parameter_list(
            operation.get(KEY_PARAMETERS),
            &self.parameter_refs,
        ));

        let mut params = Vec::new();
        let mut headers = Vec::new();
        for parameter in all_params {
            let Some(parsed) = self.parse_param(parameter) else {
                continue;
            };
            match parsed.location {
                ParamLocation::Header => headers.push(parsed),
                ParamLocation::Path | ParamLocation::Query => params.push(parsed),
            }
        }

        let body = if METHODS_WITHOUT_BODY.contains(&method) {
            None
        } else {
            resolve(operation.get(KEY_REQUEST_BODY), &self.request_body_refs)
                .filter(|node| node.is_object())
                .and_then(|node| self.parse_body(node.get(KEY_CONTENT)))
        };

        ApiOp {
            operation_id: operation_id(operation, method, path),
            method: method.to_ascii_uppercase(),
            path: path.to_string(),
            tag: first_tag(operation),
            summary: get_text(operation, KEY_SUMMARY).to_string(),
            description: get_text(operation, KEY_DESCRIPTION).to_string(),
            deprecated: matches!(operation.get(KEY_DEPRECATED), Some(Json::Bool(true))),
            params,
            headers,
            body,
            handler: extension_text(operation, EXT_JAVA_HANDLER),
        }
    }

    fn parse_param(&self, parameter: &'a Json) -> Option<Param> {
        let name = get_text(parameter, KEY_NAME);
        if name.is_empty() {
            return None;
        }
        let raw_in = get_text(parameter, KEY_IN);
        let raw_in = if raw_in.is_empty() {
            DEFAULT_LOCATION
        } else {
            raw_in
        };
        let location = match raw_in {
            IN_QUERY => ParamLocation::Query,
            IN_PATH => ParamLocation::Path,
            IN_HEADER => ParamLocation::Header,
            // OpenCollection params only support path/query/header (cookies are ignored).
            _ => return None,
        };
        let required = matches!(parameter.get(KEY_REQUIRED), Some(Json::Bool(true)));
        let schema = resolve(parameter.get(KEY_SCHEMA), &self.schema_refs);
        let mut value = sample_value(parameter, schema);
        if location == ParamLocation::Path && (value.is_empty() || value == PATH_PARAM_BAD_ZERO) {
            // An empty path value would produce `/sysUsers/`; use a readable placeholder.
            value = PATH_PARAM_FALLBACK.to_string();
        }
        let disabled = location == ParamLocation::Query && !required;
        Some(Param {
            name: name.to_string(),
            location,
            value,
            disabled,
            description: get_text(parameter, KEY_DESCRIPTION).to_string(),
        })
    }

    fn parse_body(&self, content: Option<&'a Json>) -> Option<Body> {
        let content_obj = content.and_then(Json::object_entries)?;
        if content_obj.is_empty() {
            return None;
        }
        let media_type = pick_media_type(content_obj);
        if media_type.is_empty() {
            return None;
        }
        let media = Json::object_get(content_obj, &media_type)?;
        let sample = match first_example(media) {
            Some(example) => example.clone(),
            None => sample_from_schema(media.get(KEY_SCHEMA), &self.schema_refs, 0),
        };

        if media_type.contains(MEDIA_JSON) {
            return Some(Body {
                kind: BodyKind::Json,
                data: Some(sample.to_pretty_string()),
                fields: Vec::new(),
            });
        }
        if media_type.starts_with(MEDIA_FORM_URLENCODED) {
            return Some(Body {
                kind: BodyKind::FormUrlEncoded,
                data: None,
                fields: self.form_fields(&sample, false, media.get(KEY_SCHEMA)),
            });
        }
        if media_type.starts_with(MEDIA_MULTIPART_PREFIX) {
            return Some(Body {
                kind: BodyKind::MultipartForm,
                data: None,
                fields: self.form_fields(&sample, true, media.get(KEY_SCHEMA)),
            });
        }
        let raw = match sample.as_str() {
            Some(text) => text.to_string(),
            None => sample.to_compact_string(),
        };
        Some(Body {
            kind: BodyKind::Text,
            data: Some(raw),
            fields: Vec::new(),
        })
    }

    fn form_fields(
        &self,
        sample: &Json,
        multipart: bool,
        body_schema: Option<&'a Json>,
    ) -> Vec<FormField> {
        let mut fields = Vec::new();
        let Some(sample_entries) = sample.object_entries() else {
            return fields;
        };
        let properties = resolve(body_schema, &self.schema_refs)
            .and_then(|schema| schema.get(KEY_PROPERTIES))
            .and_then(Json::object_entries);
        for (name, value) in sample_entries {
            let mut kind = FieldKind::Text;
            let text = if multipart
                && properties
                    .and_then(|props| Json::object_get(props, name))
                    .is_some_and(|schema| self.is_binary_schema(schema))
            {
                kind = FieldKind::File;
                format!("{FILE_FIELD_PREFIX}{name}{FILE_FIELD_SUFFIX}")
            } else if let Some(text) = value.as_str() {
                text.to_string()
            } else {
                value.to_compact_string()
            };
            fields.push(FormField {
                name: name.clone(),
                value: text,
                kind,
            });
        }
        fields
    }

    fn is_binary_schema(&self, schema_node: &'a Json) -> bool {
        let Some(schema) = resolve(Some(schema_node), &self.schema_refs) else {
            return false;
        };
        get_text(schema, KEY_FORMAT).eq_ignore_ascii_case(FORMAT_BINARY)
            || schema
                .get(KEY_CONTENT_MEDIA_TYPE)
                .is_some_and(|value| !value.is_null())
    }
}

// --------------------------------------------------------------- parameters

fn parameter_list<'a>(array: Option<&'a Json>, refs: &Refs<'a>) -> Vec<&'a Json> {
    let Some(items) = array.and_then(Json::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| resolve(Some(item), refs))
        .filter(|node| node.is_object())
        .collect()
}

// --------------------------------------------------------------- request body

fn pick_media_type(content: &[(String, Json)]) -> String {
    for (key, _) in content {
        if key.contains(MEDIA_JSON) {
            return key.clone();
        }
    }
    for preferred in [MEDIA_FORM_URLENCODED, MEDIA_MULTIPART_FORM] {
        if Json::object_get(content, preferred).is_some() {
            return preferred.to_string();
        }
    }
    // `content` is known non-empty above.
    content
        .first()
        .map(|(key, _)| key.clone())
        .unwrap_or_default()
}

fn first_example(media: &Json) -> Option<&Json> {
    if let Some(example) = media.get(KEY_EXAMPLE).filter(|value| !value.is_null()) {
        return Some(example);
    }
    let examples = media.get(KEY_EXAMPLES)?.object_entries()?;
    for (_, example) in examples {
        if let Some(value) = example.get(KEY_VALUE) {
            return Some(value);
        }
    }
    None
}

// --------------------------------------------------------------- schema sample

fn sample_value(parameter: &Json, schema: Option<&Json>) -> String {
    if let Some(example) = parameter.get(KEY_EXAMPLE).filter(|value| !value.is_null()) {
        return scalar(example);
    }
    if let Some(schema) = schema {
        if let Some(example) = schema.get(KEY_EXAMPLE).filter(|value| !value.is_null()) {
            return scalar(example);
        }
        if let Some(default) = schema.get(KEY_DEFAULT).filter(|value| !value.is_null()) {
            return scalar(default);
        }
        if let Some(first) = schema
            .get(KEY_ENUM)
            .and_then(Json::as_array)
            .and_then(|values| values.first())
        {
            return scalar(first);
        }
    }
    placeholder(schema)
}

fn sample_from_schema(schema_node: Option<&Json>, refs: &Refs<'_>, depth: u32) -> Json {
    let Some(schema) = resolve(schema_node, refs) else {
        return Json::String(String::new());
    };
    if depth > MAX_SCHEMA_DEPTH {
        return Json::String(String::new());
    }
    if let Some(example) = schema.get(KEY_EXAMPLE).filter(|value| !value.is_null()) {
        return example.clone();
    }
    if let Some(default) = schema.get(KEY_DEFAULT).filter(|value| !value.is_null()) {
        return default.clone();
    }
    if let Some(first) = schema
        .get(KEY_ENUM)
        .and_then(Json::as_array)
        .and_then(|values| values.first())
    {
        return first.clone();
    }
    // oneOf / anyOf: sample of the first branch; allOf: merge branch objects.
    for branch_key in [KEY_ONE_OF, KEY_ANY_OF] {
        if let Some(first) = schema
            .get(branch_key)
            .and_then(Json::as_array)
            .and_then(|branches| branches.first())
        {
            return sample_from_schema(Some(first), refs, depth + 1);
        }
    }
    if let Some(branches) = schema
        .get(KEY_ALL_OF)
        .and_then(Json::as_array)
        .filter(|branches| !branches.is_empty())
    {
        let mut merged: Vec<(String, Json)> = Vec::new();
        for branch in branches {
            if let Json::Object(sampled) = sample_from_schema(Some(branch), refs, depth + 1) {
                for (key, value) in sampled {
                    insert_or_replace(&mut merged, key, value);
                }
            }
        }
        if let Some(properties) = schema.get(KEY_PROPERTIES).and_then(Json::object_entries) {
            for (key, property) in properties {
                let value = sample_from_schema(Some(property), refs, depth + 1);
                insert_or_replace(&mut merged, key.clone(), value);
            }
        }
        return Json::Object(merged);
    }

    let mut schema_type_value = schema_type(schema);
    if schema_type_value.is_empty() && schema.get(KEY_PROPERTIES).is_some() {
        schema_type_value = TYPE_OBJECT.to_string();
    }
    match schema_type_value.as_str() {
        TYPE_OBJECT => {
            let mut object = Vec::new();
            if let Some(properties) = schema.get(KEY_PROPERTIES).and_then(Json::object_entries) {
                for (name, property) in properties {
                    object.push((
                        name.clone(),
                        sample_from_schema(Some(property), refs, depth + 1),
                    ));
                }
            }
            Json::Object(object)
        }
        TYPE_ARRAY => Json::Array(vec![sample_from_schema(
            schema.get(KEY_ITEMS),
            refs,
            depth + 1,
        )]),
        TYPE_INTEGER | TYPE_NUMBER => Json::Number(0.into()),
        TYPE_BOOLEAN => Json::Bool(false),
        _ => Json::String(default_scalar(&scalar_type(schema), Some(schema))),
    }
}

fn insert_or_replace(entries: &mut Vec<(String, Json)>, key: String, value: Json) {
    if let Some(entry) = entries.iter_mut().find(|(existing, _)| *existing == key) {
        entry.1 = value;
    } else {
        entries.push((key, value));
    }
}

fn schema_type(schema: &Json) -> String {
    match schema.get(KEY_TYPE) {
        Some(Json::String(kind)) => kind.clone(),
        Some(Json::Array(kinds)) => {
            // OpenAPI 3.1: "type": ["string", "null"].
            for candidate in kinds {
                if let Some(kind) = candidate.as_str()
                    && kind != TYPE_NULL
                {
                    return kind.to_string();
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn scalar_type(schema: &Json) -> String {
    let kind = schema_type(schema);
    if kind.is_empty() {
        TYPE_STRING.to_string()
    } else {
        kind
    }
}

fn placeholder(schema: Option<&Json>) -> String {
    match schema {
        Some(schema) => default_scalar(&scalar_type(schema), Some(schema)),
        None => default_scalar(TYPE_STRING, None),
    }
}

fn default_scalar(kind: &str, schema: Option<&Json>) -> String {
    let format = schema
        .map(|node| get_text(node, KEY_FORMAT))
        .unwrap_or_default();
    match kind {
        TYPE_INTEGER | TYPE_NUMBER => PLACEHOLDER_ZERO.to_string(),
        TYPE_BOOLEAN => PLACEHOLDER_FALSE.to_string(),
        TYPE_ARRAY => PLACEHOLDER_ARRAY.to_string(),
        TYPE_OBJECT => PLACEHOLDER_OBJECT.to_string(),
        _ => match format {
            FORMAT_EMAIL => PLACEHOLDER_EMAIL.to_string(),
            FORMAT_DATE_TIME => PLACEHOLDER_DATE_TIME.to_string(),
            FORMAT_DATE => PLACEHOLDER_DATE.to_string(),
            FORMAT_URI | FORMAT_URL => PLACEHOLDER_URI.to_string(),
            _ => PLACEHOLDER_EMPTY.to_string(),
        },
    }
}

// --------------------------------------------------------------- general helpers

fn first_tag(operation: &Json) -> String {
    if let Some(first) = operation
        .get(KEY_TAGS)
        .and_then(Json::as_array)
        .and_then(|tags| tags.first())
        && let Some(tag) = first.as_str()
        && !tag.is_empty()
    {
        return tag.to_string();
    }
    DEFAULT_TAG.to_string()
}

fn extension_text(operation: &Json, extension: &str) -> Option<String> {
    let value = get_text(operation, extension);
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn operation_id(operation: &Json, method: &str, path: &str) -> String {
    let id = get_text(operation, KEY_OPERATION_ID);
    if !id.is_empty() {
        return id.to_string();
    }
    let mut sanitized = String::with_capacity(path.len());
    let mut last_separator = false;
    for ch in path.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch);
            last_separator = false;
        } else if !last_separator {
            sanitized.push('_');
            last_separator = true;
        }
    }
    let trimmed = sanitized.trim_matches('_');
    let suffix = if trimmed.is_empty() {
        FALLBACK_OPERATION_SUFFIX
    } else {
        trimmed
    };
    format!(
        "{}{}{}",
        method.to_ascii_lowercase(),
        OPERATION_ID_FALLBACK_SEPARATOR,
        suffix
    )
}

fn ref_index<'a>(node: Option<&'a Json>) -> Refs<'a> {
    let mut index = HashMap::new();
    if let Some(entries) = node.and_then(Json::object_entries) {
        for (name, value) in entries {
            index.insert(name.as_str(), value);
        }
    }
    index
}

fn resolve<'a>(node: Option<&'a Json>, refs: &Refs<'a>) -> Option<&'a Json> {
    let node = node?;
    if node.is_null() {
        return None;
    }
    if let Some(reference) = node.get(KEY_REF).and_then(Json::as_str) {
        let name = reference.rsplit('/').next().unwrap_or(reference);
        return Some(refs.get(name).copied().unwrap_or(node));
    }
    Some(node)
}

fn first_server(root: &Json) -> String {
    let Some(server) = root
        .get(KEY_SERVERS)
        .and_then(Json::as_array)
        .and_then(|servers| servers.first())
    else {
        return String::new();
    };
    let mut url = get_text(server, KEY_URL).to_string();
    if url.is_empty() {
        return String::new();
    }
    if let Some(variables) = server.get(KEY_VARIABLES).and_then(Json::object_entries) {
        for (name, variable) in variables {
            let mut value = get_text(variable, KEY_DEFAULT).to_string();
            if value.is_empty()
                && let Some(first) = variable
                    .get(KEY_ENUM)
                    .and_then(Json::as_array)
                    .and_then(|values| values.first())
            {
                value = first.as_str().unwrap_or_default().to_string();
            }
            url = url.replace(&format!("{{{name}}}"), &value);
        }
    }
    url
}

fn get_text<'a>(node: &'a Json, key: &str) -> &'a str {
    node.get(key).and_then(Json::as_str).unwrap_or("")
}

fn scalar(node: &Json) -> String {
    match node {
        Json::Null => String::new(),
        Json::String(text) => text.clone(),
        other => other.to_compact_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENAPI_JSON: &str = r##"{
      "openapi": "3.1.0",
      "info": {"title": "demo", "version": "v0"},
      "servers": [{"url": "http://localhost:8080"}],
      "paths": {
        "/sysUsers": {
          "get": {
            "tags": ["sys-user-controller"],
            "operationId": "list",
            "summary": "用户列表",
            "description": "分页查询全部用户",
            "x-java-handler": "com.example.DemoController#list",
            "responses": {"200": {"description": "OK"}}
          },
          "post": {
            "tags": ["sys-user-controller"],
            "operationId": "save",
            "x-java-handler": "com.example.DemoController#save",
            "requestBody": {
              "required": true,
              "content": {
                "application/json": {
                  "schema": {"$ref": "#/components/schemas/SysUser"}
                }
              }
            },
            "responses": {"200": {"description": "OK"}}
          }
        },
        "/sysUsers/{id}": {
          "get": {
            "tags": ["sys-user-controller"],
            "operationId": "getById",
            "x-java-handler": "com.example.DemoController#getById",
            "parameters": [
              {"name": "id", "in": "path", "required": true, "schema": {"type": "integer", "format": "int64"}},
              {"name": "verbose", "in": "query", "schema": {"type": "boolean"}},
              {"name": "X-Trace-Id", "in": "header", "schema": {"type": "string", "example": "abc"}}
            ],
            "responses": {"200": {"description": "OK"}}
          },
          "delete": {
            "tags": ["sys-user-controller"],
            "operationId": "delete",
            "x-java-handler": "com.example.DemoController#delete",
            "parameters": [
              {"name": "id", "in": "path", "required": true, "schema": {"type": "integer"}}
            ],
            "responses": {"204": {"description": "No Content"}}
          }
        }
      },
      "components": {
        "schemas": {
          "SysUser": {
            "type": "object",
            "properties": {
              "id": {"type": "integer", "format": "int64"},
              "username": {"type": "string"},
              "tags": {"type": "array", "items": {"type": "string"}}
            }
          }
        }
      }
    }"##;

    #[test]
    fn test_parse_operations_params_body_and_handler_extension() {
        let api = parse(OPENAPI_JSON).unwrap();

        assert_eq!(api.base_url, "http://localhost:8080");
        assert_eq!(api.operations.len(), 4);

        let list = &api.operations[0];
        assert_eq!(list.method, "GET");
        assert_eq!(list.path, "/sysUsers");
        assert_eq!(list.tag, "sys-user-controller");
        assert_eq!(
            list.handler.as_deref(),
            Some("com.example.DemoController#list")
        );
        assert!(list.body.is_none());
        assert_eq!(list.summary, "用户列表");
        assert_eq!(list.description, "分页查询全部用户");

        let save = &api.operations[1];
        let body = save.body.as_ref().unwrap();
        assert_eq!(body.kind, BodyKind::Json);
        let data = body.data.as_deref().unwrap();
        assert!(data.contains("\"username\": \"\""));
        // Property order follows the schema declaration order.
        let id_pos = data.find("\"id\"").unwrap();
        let username_pos = data.find("\"username\"").unwrap();
        let tags_pos = data.find("\"tags\"").unwrap();
        assert!(id_pos < username_pos && username_pos < tags_pos);

        let get_by_id = &api.operations[2];
        assert_eq!(get_by_id.params.len(), 2);
        assert_eq!(get_by_id.params[0].name, "id");
        assert_eq!(get_by_id.params[0].location, ParamLocation::Path);
        assert_eq!(get_by_id.params[0].value, "1");
        assert!(!get_by_id.params[0].disabled);
        assert_eq!(get_by_id.params[1].name, "verbose");
        assert_eq!(get_by_id.params[1].location, ParamLocation::Query);
        assert_eq!(get_by_id.params[1].value, "false");
        assert!(get_by_id.params[1].disabled);
        assert_eq!(get_by_id.headers.len(), 1);
        assert_eq!(get_by_id.headers[0].name, "X-Trace-Id");
        assert_eq!(get_by_id.headers[0].value, "abc");
    }

    #[test]
    fn test_parse_form_bodies_multipart_and_nullable_type() {
        let json = r##"{
          "servers": [{"url": "http://localhost:{port}", "variables": {"port": {"default": "9090"}}}],
          "paths": {
            "/upload": {
              "post": {
                "parameters": [
                  {"name": "file", "in": "cookie", "schema": {"type": "string"}},
                  {"name": "q", "in": "query", "required": true, "schema": {"type": ["string", "null"]}}
                ],
                "requestBody": {
                  "content": {
                    "multipart/form-data": {
                      "schema": {
                        "type": "object",
                        "properties": {
                          "title": {"type": "string"},
                          "avatar": {"type": "string", "format": "binary"}
                        }
                      },
                      "example": {"title": "hello", "avatar": "x"}
                    }
                  }
                }
              },
              "put": {
                "requestBody": {
                  "content": {
                    "application/x-www-form-urlencoded": {
                      "schema": {
                        "type": "object",
                        "properties": {
                          "name": {"type": "string"},
                          "size": {"type": "integer"}
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }"##;
        let api = parse(json).unwrap();
        assert_eq!(api.base_url, "http://localhost:9090");
        let upload = &api.operations[0];
        assert_eq!(upload.params.len(), 1);
        assert_eq!(upload.params[0].location, ParamLocation::Query);
        assert!(!upload.params[0].disabled);
        let body = upload.body.as_ref().unwrap();
        assert_eq!(body.kind, BodyKind::MultipartForm);
        assert_eq!(body.fields.len(), 2);
        assert_eq!(body.fields[0].name, "title");
        assert_eq!(body.fields[0].kind, FieldKind::Text);
        assert_eq!(body.fields[1].name, "avatar");
        assert_eq!(body.fields[1].kind, FieldKind::File);
        assert_eq!(body.fields[1].value, "./avatar.bin");

        let put = &api.operations[1];
        let form = put.body.as_ref().unwrap();
        assert_eq!(form.kind, BodyKind::FormUrlEncoded);
        assert_eq!(form.fields[0].value, "");
        assert_eq!(form.fields[1].value, "0");
    }

    #[test]
    fn test_all_of_merge_and_operation_id_fallback() {
        let json = r##"{
          "paths": {
            "/a b/{id}": {
              "patch": {
                "requestBody": {
                  "content": {
                    "application/json": {
                      "schema": {
                        "allOf": [
                          {"type": "object", "properties": {"a": {"type": "string"}}},
                          {"type": "object", "properties": {"b": {"type": "integer"}}}
                        ],
                        "properties": {"c": {"type": "boolean"}}
                      }
                    }
                  }
                }
              }
            }
          }
        }"##;
        let api = parse(json).unwrap();
        let op = &api.operations[0];
        assert_eq!(op.operation_id, "patch_a_b_id");
        assert_eq!(op.tag, "default");
        let data = op.body.as_ref().unwrap().data.as_deref().unwrap();
        assert_eq!(data, "{\n  \"a\": \"\",\n  \"b\": 0,\n  \"c\": false\n}");
    }

    #[test]
    fn test_rejects_non_object_root() {
        assert!(parse("[]").is_err());
        assert!(parse("not-json").is_err());
        assert!(parse("{}").unwrap().operations.is_empty());
    }
}
