Use `gmail.send_message` with `message.raw` (with optional `message.threadId`).

`raw` is the prepared base64url-encoded RFC message, including the intended
headers and body. Flat recipient, subject, body or `message_id` arguments are
not accepted by this schema. For a reply, prepare the correct thread and reply
headers from the original message; do not guess recipients or identifiers.
A qualified usage prepares and validates this message before the API step.

Send only content and recipients authorized by the user.

This is an external write through host HTTP egress. Configured Google
credentials, applicable OAuth scope, current kernel Tool policy and technical
constraints apply. Existing legacy approval gates remain until their supported
cutover; do not invent an additional v3 per-call approval lease.

The handler forwards the nested message/draft object and returns an API object
under the permissive output schema. Treat dispatch/HTTP errors as failures. An
unknown outcome does not prove no write occurred: reconcile before retrying,
and never announce success from input validation alone.
