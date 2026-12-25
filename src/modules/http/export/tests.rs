use super::*;

fn sample_spec() -> HttpRequestSpec {
    HttpRequestSpec {
        name: "Create User".to_string(),
        method: HttpMethod::Post,
        url: "https://api.example.com/users".to_string(),
        params: vec![KeyValuePair::new("role", "admin")],
        headers: vec![KeyValuePair::new("Content-Type", "application/json")],
        body: "{\n  \"name\": \"alice\"\n}".to_string(),
        auth: AuthConfig::Bearer {
            token: "secret123".to_string(),
        },
        folder: None,
        body_type: BodyType::Raw,
        form_fields: Vec::new(),
    }
}

#[test]
fn test_curl_and_xh_export() {
    let spec = sample_spec();
    let curl = to_curl(&spec);
    assert!(curl.contains("curl -X POST 'https://api.example.com/users?role=admin'"));
    assert!(curl.contains("Authorization: Bearer secret123"));

    let xh = to_xh(&spec);
    assert!(xh.contains("xh POST 'https://api.example.com/users'"));
    assert!(xh.contains("'role==admin'"));
    assert!(xh.contains("--auth-type=bearer --auth='secret123'"));
}

#[test]
fn test_bruno_roundtrip() {
    let spec = sample_spec();
    let bru = to_bruno_bru(&spec);
    let parsed = parse_bruno_bru(&bru).expect("parse bru");
    assert_eq!(parsed.name, "Create User");
    assert_eq!(parsed.method, HttpMethod::Post);
    assert_eq!(parsed.url, "https://api.example.com/users");
    assert_eq!(parsed.params.len(), 1);
    assert_eq!(parsed.headers.len(), 1);
    assert_eq!(
        parsed.auth,
        AuthConfig::Bearer {
            token: "secret123".to_string()
        }
    );
    assert!(parsed.body.contains("\"alice\""));
}

#[test]
fn test_postman_roundtrip() {
    let spec = sample_spec();
    let json_str = to_postman_v21(&spec);
    let val: Value = serde_json::from_str(&json_str).expect("valid json");
    let items = parse_postman_collection(&val).expect("parse postman");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Create User");
    assert_eq!(items[0].method, HttpMethod::Post);
    assert_eq!(items[0].url, "https://api.example.com/users");
    assert_eq!(items[0].params.len(), 1);
    assert_eq!(
        items[0].auth,
        AuthConfig::Bearer {
            token: "secret123".to_string()
        }
    );
}

#[test]
fn test_postman_nested_folders() {
    let val: Value = serde_json::from_str(
    r#"{
      "info": { "name": "My API", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
      "item": [
        { "name": "Health", "request": { "method": "GET", "url": "https://api.example.com/health" } },
        {
          "name": "Users",
          "item": [
            { "name": "List Users", "request": { "method": "GET", "url": "https://api.example.com/users" } },
            {
              "name": "Admin",
              "item": [
                { "name": "Ban", "request": { "method": "POST", "url": "https://api.example.com/users/1/ban" } }
              ]
            }
          ]
        }
      ]
    }"#,
)
.unwrap();
    let bundle = bundle_from_requests(parse_postman_collection(&val).expect("parse"));
    assert_eq!(bundle.requests.len(), 3);
    let folder_of = |name: &str| {
        bundle
            .requests
            .iter()
            .find(|r| r.name == name)
            .unwrap()
            .folder
            .clone()
    };
    assert_eq!(folder_of("Health"), Some("My API".to_string()));
    assert_eq!(folder_of("List Users"), Some("My API/Users".to_string()));
    assert_eq!(folder_of("Ban"), Some("My API/Users/Admin".to_string()));
    assert_eq!(
        bundle.folders,
        vec![
            "My API".to_string(),
            "My API/Users".to_string(),
            "My API/Users/Admin".to_string(),
        ]
    );
}

#[test]
fn test_bruno_zip_import_with_nested_folders() {
    use std::io::Write;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        let entries: &[(&str, &str)] = &[
            (
                "my-api/bruno.json",
                r#"{"version":"1","name":"My API","type":"collection"}"#,
            ),
            ("my-api/collection.bru", "meta {\n  name: My API\n}\n"),
            (
                "my-api/health.bru",
                "meta {\n  name: Health Check\n  type: http\n  seq: 1\n}\nget {\n  url: https://api.example.com/health\n  body: none\n  auth: none\n}\n",
            ),
            (
                "my-api/auth/folder.bru",
                "meta {\n  name: Authentication\n}\n",
            ),
            (
                "my-api/auth/login.bru",
                "meta {\n  name: Login\n  type: http\n  seq: 1\n}\npost {\n  url: https://api.example.com/login\n  body: json\n  auth: none\n}\n",
            ),
            (
                "my-api/auth/oauth/token.bru",
                "meta {\n  name: Token\n  type: http\n  seq: 1\n}\npost {\n  url: https://api.example.com/oauth/token\n  body: none\n  auth: none\n}\n",
            ),
            (
                "my-api/environments/dev.bru",
                "meta {\n  name: dev\n}\nvars {\n  base: https://api.example.com\n}\n",
            ),
        ];
        for (path, content) in entries {
            zw.start_file(*path, opts).unwrap();
            zw.write_all(content.as_bytes()).unwrap();
        }
        zw.finish().unwrap();
    }
    let bundle = import_zip(buf.get_ref(), "fallback").expect("import zip");
    let names: Vec<&str> = bundle.requests.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["Login", "Token", "Health Check"]);
    let folder_of = |name: &str| {
        bundle
            .requests
            .iter()
            .find(|r| r.name == name)
            .unwrap()
            .folder
            .clone()
    };
    assert_eq!(folder_of("Health Check"), Some("My API".to_string()));
    assert_eq!(
        folder_of("Login"),
        Some("My API/Authentication".to_string())
    );
    assert_eq!(
        folder_of("Token"),
        Some("My API/Authentication/oauth".to_string())
    );
    assert!(bundle.folders.contains(&"My API".to_string()));
    assert!(
        bundle
            .folders
            .contains(&"My API/Authentication".to_string())
    );
    assert!(
        bundle
            .folders
            .contains(&"My API/Authentication/oauth".to_string())
    );
    assert_eq!(bundle.environments.len(), 1);
    assert_eq!(bundle.environments[0].name, "dev");
    assert_eq!(bundle.environments[0].vars[0].key, "base");
    assert_eq!(
        bundle.environments[0].vars[0].value,
        "https://api.example.com"
    );
}

#[test]
fn test_parse_bruno_env_bru() {
    let content = r#"meta {
  name: Local
}
vars {
  baseUrl: http://localhost:3000
  ~optional: ""
}
vars:secret [
  token: secret-abc
]
"#;
    let env = parse_bruno_env_bru(content, "fallback").expect("parse env");
    assert_eq!(env.name, "Local");
    assert_eq!(env.vars.len(), 3);
    assert_eq!(env.vars[0].key, "baseUrl");
    assert_eq!(env.vars[0].value, "http://localhost:3000");
    assert!(!env.vars[1].enabled);
    assert_eq!(env.vars[2].key, "token");
    assert_eq!(env.vars[2].value, "secret-abc");
}

#[test]
fn test_form_data_export_roundtrip() {
    let mut spec = sample_spec();
    spec.body_type = BodyType::FormData;
    spec.form_fields = vec![
        FormField::new("title", "hello", false),
        FormField::new("avatar", "/tmp/a.png", true),
    ];
    let curl = to_curl(&spec);
    assert!(curl.contains("-F 'title=hello'"));
    assert!(curl.contains("-F 'avatar=@/tmp/a.png'"));
    assert!(!curl.contains("Content-Type"));

    let bru = to_bruno_bru(&spec);
    assert!(bru.contains("body: multipart-form-data"));
    let parsed = parse_bruno_bru(&bru).expect("parse bru");
    assert_eq!(parsed.body_type, BodyType::FormData);
    assert_eq!(parsed.form_fields.len(), 2);
    assert_eq!(parsed.form_fields[0].key, "title");
    assert_eq!(parsed.form_fields[0].value, "hello");
    assert!(parsed.form_fields[1].is_file);
    assert_eq!(parsed.form_fields[1].value, "/tmp/a.png");
}

#[test]
fn test_parse_curl_and_extract_json() {
    let cmd = r#"curl -X POST 'https://api.example.com/login?remember=true' \
      -H 'Content-Type: application/json' \
      -H 'Authorization: Bearer tok_123' \
      -d '{"user":"alice"}'"#;
    let spec = parse_curl(cmd).expect("parse curl");
    assert_eq!(spec.method, HttpMethod::Post);
    assert_eq!(spec.url, "https://api.example.com/login");
    assert_eq!(spec.params.len(), 1);
    assert_eq!(spec.params[0].key, "remember");
    assert_eq!(spec.params[0].value, "true");
    assert_eq!(
        spec.auth,
        AuthConfig::Bearer {
            token: "tok_123".to_string()
        }
    );
    assert!(spec.body.contains("alice"));

    let json = r#"{"data":{"access_token":"xyz_999","expires":3600}}"#;
    assert_eq!(
        extract_json_path(json, "data.access_token").unwrap(),
        "xyz_999"
    );
    assert_eq!(extract_json_path(json, "data.expires").unwrap(), "3600");
}
