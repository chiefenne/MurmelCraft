//! The chat's relay on its own (`murmel-chat-relay --chat-relay PORT
//! TOKEN`): the same MCP relay that `murmelcraft` and `murmel` serve, for
//! the tests and for agent apps started by hand.

fn main() {
    std::process::exit(murmel_chat::relay::run_if_asked().unwrap_or_else(|| {
        eprintln!(
            "usage: murmel-chat-relay {} PORT TOKEN",
            murmel_chat::relay::ARG
        );
        2
    }));
}
