//! Canonical linked Gmail definitions, shared by installation and native binding.

pub const GMAIL_MANIFEST: &str = include_str!("../../assets/gmail/manifest.toml");

pub fn gmail_input_schema(capability: &str) -> Option<&'static str> {
    Some(match capability {
        "gmail.list_messages" => {
            include_str!("../../assets/gmail/schemas/gmail/list_messages.input.v1.json")
        }
        "gmail.get_message" => {
            include_str!("../../assets/gmail/schemas/gmail/get_message.input.v1.json")
        }
        "gmail.send_message" => {
            include_str!("../../assets/gmail/schemas/gmail/send_message.input.v1.json")
        }
        "gmail.create_draft" => {
            include_str!("../../assets/gmail/schemas/gmail/create_draft.input.v1.json")
        }
        "gmail.reply_to_message" => {
            include_str!("../../assets/gmail/schemas/gmail/reply_to_message.input.v1.json")
        }
        "gmail.trash_message" => {
            include_str!("../../assets/gmail/schemas/gmail/trash_message.input.v1.json")
        }
        _ => return None,
    })
}
