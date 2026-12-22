# Communications

Inbound email uses the craft-jmap protocol core (no sockets in the pinned crate) plus a mock/provider adapter. MIME parsing follows craft-mime. Outbound mail and SMS go through provider traits. Calendar sync records CalDAV UIDs; craft-dav parses Multi-Status XML and does not open sockets.

Job filing matches job number in the subject, participant email, or reply thread. Unmatched messages stay in the inbox. Opt-outs skip sends. Inbound bodies are untrusted.
