use serde_json::{Value, json};

/// Current declaration/registration/normalization share one schema selection.
/// Historical named schemas remain resolvable under their original contracts.
pub(super) fn current_builtin_input_schema_ref(schema_name: &str) -> String {
    let revision = if schema_name == "json" { 2 } else { 1 };
    format!("schemas/builtin/{schema_name}.input.v{revision}.json")
}

pub(crate) fn resolve_builtin_input_schema_ref(reference: &str) -> Option<Value> {
    Some(match reference {
        "schemas/builtin/pure_review-invoke_original.input.v1.json" => json!({
            "type":"object", "properties":{}, "additionalProperties":false
        }),
        "schemas/builtin/model_encoding.input.v1.json" => json!({
            "type":"object","properties":{
                "specification":{"type":"string","pattern":"^[0-9a-f]{64}$"},
                "artifact_set":{"type":"string","pattern":"^[0-9a-f]{64}$"},
                "probes_json":{"type":"string","minLength":1},"template_utf8":{"type":"string"}},
            "required":["specification","artifact_set","probes_json"],"additionalProperties":false
        }),
        "schemas/builtin/source_inspection.input.v1.json" => json!({
            "type":"object","properties":{"source":{"type":"string"},
                "sources":{"type":"object","propertyNames":{"minLength":1},"additionalProperties":{"type":"string"}}},
            "additionalProperties":false,"oneOf":[{"required":["source"]},{"required":["sources"]}]
        }),
        "schemas/builtin/prefix_source.input.v1.json" => json!({
            "type":"object","properties":{
                "operation":{"type":"string","enum":["read","retain_observation"]},
                "source":{"type":"object","properties":{
                    "profile":{"type":"string","pattern":"^[a-z][a-z0-9-]{0,63}$"},
                    "source_id":{"type":"string","format":"uuid"},
                    "revision":{"type":"integer","minimum":1,"maximum":9007199254740991_u64},
                    "registration_sha256":{"type":"string","pattern":"^[0-9a-f]{64}$"}},
                    "required":["profile","source_id","revision","registration_sha256"],"additionalProperties":false},
                "diagnostic_bytes":{"type":"string","minLength":1}},
            "required":["operation","source"],"additionalProperties":false,
            "oneOf":[{"properties":{"operation":{"const":"read"}},"not":{"required":["diagnostic_bytes"]}},
                {"properties":{"operation":{"const":"retain_observation"}},"required":["diagnostic_bytes"]}]
        }),
        "schemas/builtin/prefix_generation.input.v1.json" => json!({
            "type":"object","properties":{"operation":{"type":"string","enum":["read","retain"]},
                "profile":{"type":"string","pattern":"^[a-z][a-z0-9-]{0,63}$"},
                "generation":{"type":"string","pattern":"^[0-9a-f]{64}$"},
                "expected_profile_revision":{"type":"integer","minimum":1,"maximum":9007199254740991_u64},
                "generation_bytes":{"type":"string","minLength":1}},
            "required":["operation","profile"],"additionalProperties":false,
            "oneOf":[{"properties":{"operation":{"const":"read"}},"required":["generation"]},
                {"properties":{"operation":{"const":"retain"}},"required":["expected_profile_revision","generation_bytes"]}]
        }),
        "schemas/builtin/echo.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "Message to echo" }
            },
            "required": ["message"],
            "additionalProperties": false
        }),
        "schemas/builtin/time.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["now", "parse", "convert", "format", "diff"],
                    "description": "Time operation to perform. Defaults to now."
                },
                "input": { "type": "string", "description": "Timestamp input for parse, convert, format, or diff" },
                "timestamp": { "type": "string", "description": "Alias for input" },
                "timestamp2": { "type": "string", "description": "Second timestamp for diff" },
                "timezone": { "type": "string", "description": "IANA timezone name" },
                "from_timezone": { "type": "string", "description": "IANA timezone for interpreting the input" },
                "to_timezone": { "type": "string", "description": "IANA timezone for conversion output" },
                "format": { "type": "string", "description": "strftime format string for format operation" },
                "format_string": { "type": "string", "description": "Alias for format" }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/json.input.v2.json" => json!({
            "type":"object",
            "oneOf":[
                resolve_builtin_input_schema_ref("schemas/builtin/json.input.v1.json")?,
                {"type":"object","properties":{
                    "operation":{"type":"string","const":"parse_strict"},
                    "data":{"type":"string","description":"One complete JSON text; duplicate keys are rejected at every object depth"}},
                    "required":["operation","data"],"additionalProperties":false}
            ]
        }),
        "schemas/builtin/json.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["parse", "stringify", "query", "validate", "sha256_utf8"]
                },
                "data": { "description": "JSON string or JSON value to process" },
                "path": { "type": "string", "description": "Dot/bracket path for query operation" }
            },
            "required": ["operation", "data"],
            "additionalProperties": false
        }),
        "schemas/builtin/http.input.v1.json" => http_schema(false),
        "schemas/builtin/http-save.input.v1.json" => http_schema(true),
        "schemas/builtin/sweep_validated_components.input.v1.json" => json!({
            "type": "object",
            "properties": { "scope_ticket": { "type": "string", "minLength": 1 } },
            "required": ["scope_ticket"],
            "additionalProperties": false
        }),
        "schemas/builtin/store_prefix_bundle.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "scope_ticket": { "type": "string", "minLength": 1 },
                "bundle": { "type": "string" },
                "generation_ms": { "type": "integer", "minimum": 0 }
            },
            "required": ["scope_ticket", "bundle", "generation_ms"],
            "additionalProperties": false
        }),
        "schemas/builtin/memory_search.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Preferred natural language search query for persistent memory"
                },
                "q": {
                    "type": "string",
                    "description": "Alias for query"
                },
                "text": {
                    "type": "string",
                    "description": "Alias for query"
                },
                "pattern": {
                    "type": "string",
                    "description": "Alias for query"
                },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": u32::MAX,
                    "default": 5,
                    "description": "Requested maximum number of memory results. Positive backend-representable counts are preserved; resource failures are reported instead of silently reducing the count."
                }
            },
            "required": ["query"],
            "additionalProperties": false
        }),
        "schemas/builtin/memory_write.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "content": {
                    "type": "string",
                    "description": "Full content to write or append"
                },
                "target": {
                    "type": "string",
                    "description": "Where to write: 'memory' for MEMORY.md, 'daily_log' for today's log, 'heartbeat' for HEARTBEAT.md checklist, 'bootstrap' to clear BOOTSTRAP.md (content is ignored; the file is always cleared), or a relative memory document path.",
                    "default": "daily_log"
                },
                "append": {
                    "type": "boolean",
                    "description": "Append to existing content when true; replace when false",
                    "default": true
                },
                "metadata": {
                    "type": "object",
                    "description": "Optional document metadata such as skip_indexing or skip_versioning"
                },
                "old_string": {
                    "type": "string",
                    "description": "Exact text to replace; switches to patch mode"
                },
                "new_string": {
                    "type": "string",
                    "description": "Replacement text for patch mode"
                },
                "replace_all": {
                    "type": "boolean",
                    "description": "Replace every old_string occurrence in patch mode",
                    "default": false
                },
                "timezone": {
                    "type": "string",
                    "description": "IANA timezone used only for daily_log target date resolution"
                }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/memory_read.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Relative memory document path to read"
                }
            },
            "required": ["path"],
            "additionalProperties": false
        }),
        "schemas/builtin/memory_tree.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Relative memory directory path to list; omit for the memory root",
                    "default": ""
                },
                "depth": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 4294967295_u64,
                    "description": "Directory depth to include. Omission uses the live Memory tree default; values above the live maximum are rejected, never clamped. Result value limits still apply."
                }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/shell.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "Shell command to execute" },
                "workdir": { "type": "string", "description": "Optional scoped working directory" },
                "timeout": { "type": "integer", "minimum": 1, "description": "Timeout in seconds" }
            },
            "required": ["command"],
            "additionalProperties": false
        }),
        "schemas/builtin/spawn_subagent.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "flavor_id": {
                    "type": "string",
                    "enum": [
                        "general",
                        "researcher",
                        "coder",
                        "explorer"
                    ],
                    "description": "Subagent flavor. general: read/search only, bounded task. researcher: + web search, prefer evidence over mutation. coder: read/write/shell, file-focused execution. explorer: read/search, deep analysis, no writes."
                },
                "task": {
                    "type": "string",
                    "description": "Task for the child subagent run"
                },
                "handoff": {
                    "type": "string",
                    "description": "Optional context to pass to the child subagent"
                },
                "workflow": {
                    "type": "object",
                    "properties": {
                        "recipe_id": {
                            "type": "string",
                            "format": "uuid",
                            "description": "Stable approved Recipe UUID in the parent task's retained catalogue."
                        },
                        "variant": {
                            "type": "string",
                            "minLength": 1,
                            "description": "Exact retained Recipe variant key."
                        }
                    },
                    "required": [
                        "recipe_id",
                        "variant"
                    ],
                    "additionalProperties": false
                },
                "inputs": {
                    "type": "object",
                    "description": "Complete typed child inputs; validated against the selected retained Recipe before admission."
                }
            },
            "additionalProperties": false,
            "oneOf": [
                {
                    "required": [
                        "workflow",
                        "inputs"
                    ],
                    "not": {
                        "anyOf": [
                            {
                                "required": [
                                    "flavor_id"
                                ]
                            },
                            {
                                "required": [
                                    "task"
                                ]
                            },
                            {
                                "required": [
                                    "handoff"
                                ]
                            }
                        ]
                    }
                },
                {
                    "required": [
                        "flavor_id",
                        "task"
                    ],
                    "not": {
                        "anyOf": [
                            {
                                "required": [
                                    "workflow"
                                ]
                            },
                            {
                                "required": [
                                    "inputs"
                                ]
                            }
                        ]
                    }
                }
            ]
        }),
        "schemas/builtin/read_file.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Scoped path to read" },
                "representation": {
                    "type": "string",
                    "enum": ["numbered_lines", "raw_utf8_preserved"],
                    "description": "Numbered line preview by default; raw_utf8_preserved returns a complete bounded UTF-8 source capture without normalization and forbids offset/limit"
                },
                "offset": { "type": "integer", "minimum": 0, "description": "1-based starting line; 0 starts at the beginning" },
                "limit": { "type": "integer", "minimum": 0, "description": "Maximum lines to return" }
            },
            "required": ["path"],
            "additionalProperties": false,
            "oneOf": [
                {"properties": {"representation": {"enum": ["numbered_lines"]}}},
                {
                    "required": ["representation"],
                    "properties": {"representation": {"const": "raw_utf8_preserved"}},
                    "not": {"anyOf": [{"required": ["offset"]}, {"required": ["limit"]}]}
                }
            ]
        }),
        "schemas/builtin/write_file.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Scoped path to write" },
                "content": { "type": "string", "description": "Complete file content" }
            },
            "required": ["path", "content"],
            "additionalProperties": false
        }),
        "schemas/builtin/list_dir.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Scoped directory path. Defaults to the workspace root." },
                "recursive": { "type": "boolean", "description": "Whether to list recursively" },
                "max_depth": { "type": "integer", "minimum": 0, "description": "Maximum recursive depth" }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/glob.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Glob pattern relative to path" },
                "path": { "type": "string", "description": "Scoped root path. Defaults to the workspace root." },
                "max_results": { "type": "integer", "minimum": 0 }
            },
            "required": ["pattern"],
            "additionalProperties": false
        }),
        "schemas/builtin/grep.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Regular expression to search for" },
                "path": { "type": "string", "description": "Scoped file or directory path. Defaults to the workspace root." },
                "glob": { "type": "string", "description": "Optional glob filter relative to path" },
                "type_filter": { "type": "string", "description": "Optional file type filter" },
                "output_mode": {
                    "type": "string",
                    "enum": ["content", "files_with_matches", "count"],
                    "description": "Output mode. Defaults to files_with_matches."
                },
                "case_insensitive": { "type": "boolean" },
                "multiline": { "type": "boolean" },
                "context": { "type": "integer", "minimum": 0 },
                "before_context": { "type": "integer", "minimum": 0 },
                "after_context": { "type": "integer", "minimum": 0 },
                "head_limit": { "type": "integer", "minimum": 0 },
                "offset": { "type": "integer", "minimum": 0 }
            },
            "required": ["pattern"],
            "additionalProperties": false
        }),
        "schemas/builtin/apply_patch.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Scoped file path to patch" },
                "old_string": { "type": "string", "description": "Exact text to replace" },
                "new_string": { "type": "string", "description": "Replacement text" },
                "replace_all": { "type": "boolean", "description": "Replace every match instead of exactly one" }
            },
            "required": ["path", "old_string", "new_string"],
            "additionalProperties": false
        }),
        "schemas/builtin/file_exists.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Scoped path to check for existence" }
            },
            "required": ["path"],
            "additionalProperties": false
        }),
        "schemas/builtin/extension_search.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Optional search query for locally available Reborn extensions. Omit to list all extensions." }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/extension_install.input.v1.json"
        | "schemas/builtin/extension_activate.input.v1.json"
        | "schemas/builtin/extension_remove.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "extension_id": { "type": "string", "description": "Extension id from extension_search results" }
            },
            "required": ["extension_id"],
            "additionalProperties": false
        }),
        "schemas/builtin/skill_list.input.v1.json" => json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }),
        "schemas/builtin/skill_install.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "Optional skill name to use for the installed SKILL.md document"
                },
                "content": {
                    "type": "string",
                    "description": "Raw SKILL.md content to install, or plain Markdown when name is provided"
                },
                "url": {
                    "type": "string",
                    "description": "HTTPS URL to a SKILL.md document, ZIP bundle, or GitHub skill repository/tree to fetch and install"
                }
            },
            "oneOf": [
                { "required": ["content"] },
                { "required": ["url"] }
            ],
            "additionalProperties": false
        }),
        "schemas/builtin/skill_remove.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "Name of the installed skill to remove" }
            },
            "required": ["name"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_create.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "Human-readable trigger name. Runtime validation caps UTF-8 content at 256 bytes."
                },
                "prompt": {
                    "type": "string",
                    "description": "Prompt submitted when the trigger fires. Runtime validation caps UTF-8 content at 32768 bytes."
                },
                "cron": { "type": "string", "description": "Five-, six-, or seven-field cron expression; fire cadence must be at least one minute" }
            },
            "required": ["name", "prompt", "cron"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_list.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "limit": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 100,
                    "description": "Maximum triggers to return. Defaults to 100."
                }
            },
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_remove.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "trigger_id": { "type": "string", "description": "Trigger id returned by trigger_create or trigger_list" }
            },
            "required": ["trigger_id"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_get.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "trigger_id": { "type": "string", "description": "Trigger id to retrieve" }
            },
            "required": ["trigger_id"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_update.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "trigger_id": { "type": "string", "description": "Trigger id to update" },
                "name": { "type": "string", "description": "New human-readable trigger name" },
                "cron": { "type": "string", "description": "New five-, six-, or seven-field cron expression" },
                "prompt": { "type": "string", "description": "New prompt submitted when the trigger fires" },
                "completion_policy": {
                    "type": "string",
                    "enum": ["recurring", "complete_after_first_fire"],
                    "description": "Completion policy for the trigger"
                }
            },
            "required": ["trigger_id"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_set_state.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "trigger_id": { "type": "string", "description": "Trigger id to update" },
                "state": {
                    "type": "string",
                    "enum": ["paused", "scheduled"],
                    "description": "Target state: paused or scheduled (resume)"
                }
            },
            "required": ["trigger_id", "state"],
            "additionalProperties": false
        }),
        "schemas/builtin/trigger_run_history.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "trigger_id": { "type": "string", "description": "Trigger id to retrieve run history for" },
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 50,
                    "default": 20,
                    "description": "Maximum number of run records to return"
                }
            },
            "required": ["trigger_id"],
            "additionalProperties": false
        }),

        // Phase P §0.22 — generic component-DB tool (pure ops: compute_hash,
        // extract_section; DB-backed ops: read_hash, read_row, upsert, mark_stale).
        "schemas/builtin/component_db.input.v1.json" => json!({
            "type": "object",
            "properties": {
                "op": {
                    "type": "string",
                    "enum": [
                        "compute_hash",
                        "extract_section",
                        "read_hash",
                        "read_row",
                        "upsert",
                        "mark_stale"
                    ],
                    "description": "Operation to perform. compute_hash and extract_section are pure (no backend required). All others require a wired Postgres backend."
                },
                "text": {
                    "type": "string",
                    "description": "Input text for compute_hash"
                },
                "markdown": {
                    "type": "string",
                    "description": "Markdown document for extract_section"
                },
                "title": {
                    "type": "string",
                    "description": "Section heading to extract (case-insensitive match, supports numbered headings)"
                },
                "user_id": {
                    "type": "string",
                    "description": "User id scope for DB operations"
                },
                "project_id": {
                    "type": "string",
                    "description": "Project id scope for DB operations"
                },
                "name": {
                    "type": "string",
                    "description": "Row name for read_hash, read_row"
                },
                "fields": {
                    "type": "object",
                    "description": "Row fields for upsert (name, description, content, content_hash required; source, similarity_parent_id, replaces_id, consumer_tags optional)"
                }
            },
            "required": ["op"],
            "additionalProperties": false
        }),
        _ => return None,
    })
}

fn http_schema(require_save_to: bool) -> Value {
    let mut properties = json!({
        "url": { "type": "string", "description": "Absolute HTTP or HTTPS URL" },
        "method": {
            "type": "string",
            "enum": ["get", "post", "put", "patch", "delete", "head"],
            "description": "HTTP method. Defaults to get."
        },
        "headers": {
            "description": "HTTP headers as an object or array of {name,value} entries",
            "oneOf": [
                {
                    "type": "object",
                    "additionalProperties": { "type": "string" }
                },
                {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "value": { "type": "string" }
                        },
                        "required": ["name", "value"],
                        "additionalProperties": false
                    }
                }
            ]
        },
        "body": {
            "description": "String or JSON request body",
            "type": ["string", "object", "array", "number", "boolean", "null"]
        },
        "body_base64": { "type": "string", "description": "Base64-encoded request body" },
        "response_body_limit": response_body_limit_schema(require_save_to),
        "timeout_ms": {
            "type": "integer",
            "minimum": 1,
            "maximum": u32::MAX,
            "description": "Exact positive request timeout in milliseconds, representable by the HTTP request type. Omission uses the acknowledged instance host HTTP default."
        }
    });
    let mut required = vec!["url"];
    if require_save_to {
        properties["save_to"] = json!({
            "type": "string",
            "description": "Scoped path to save the sanitized response body for builtin.http.save instead of inlining body data, e.g. /workspace/response.json"
        });
        required.push("save_to");
    }

    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

fn response_body_limit_schema(require_save_to: bool) -> Value {
    json!({"type":"integer","minimum":1,"maximum":isize::MAX as u64,
        "description":if require_save_to {"Exact maximum fetched response body bytes before sanitization and saving. Omission uses the acknowledged instance default; overflow fails."} else {"Exact maximum response bytes to fetch. Omission uses the acknowledged instance default; overflow fails. Complete sanitized text or binary output is returned without formatting truncation."}})
}

#[cfg(test)]
mod strict_json_schema_tests {
    use super::*;

    #[test]
    fn strict_json_uses_a_successor_schema_without_widening_the_original() {
        let legacy =
            resolve_builtin_input_schema_ref("schemas/builtin/json.input.v1.json").unwrap();
        assert_eq!(
            legacy,
            json!({
                "type":"object","properties":{
                    "operation":{"type":"string","enum":["parse","stringify","query","validate","sha256_utf8"]},
                    "data":{"description":"JSON string or JSON value to process"},
                    "path":{"type":"string","description":"Dot/bracket path for query operation"}},
                "required":["operation","data"],"additionalProperties":false
            })
        );
        let original = jsonschema::validator_for(&legacy).unwrap();
        let current =
            resolve_builtin_input_schema_ref(&current_builtin_input_schema_ref("json")).unwrap();
        let successor = jsonschema::validator_for(&current).unwrap();
        let strict = json!({"operation":"parse_strict","data":"{\"x\":1}"});
        assert!(!original.is_valid(&strict));
        assert!(successor.is_valid(&strict));
        for bad in [
            json!({"operation":"parse_strict"}),
            json!({"operation":"parse_strict","data":null}),
            json!({"operation":"parse_strict","data":{"x":1}}),
            json!({"operation":"parse_strict","data":"{}","path":"x"}),
            json!({"operation":"parse_strict","data":"{}","extra":true}),
        ] {
            assert!(!successor.is_valid(&bad));
        }
        let old_query = json!({"operation":"query","data":{"x":1},"path":"x"});
        assert!(original.is_valid(&old_query));
        assert!(successor.is_valid(&old_query));
        let manifest = super::super::json::manifest().unwrap();
        assert_eq!(
            manifest.input_schema_ref.as_str(),
            current_builtin_input_schema_ref("json")
        );
    }
}
