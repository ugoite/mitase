# Native test audit release fixture

This compact fixture keeps one exact native test as the sole Proof owner and
registers a second exact test as supporting audit evidence. The packaged
release smoke adds an unregistered third test to a temporary copy and checks
that Strict reports it without changing the owner or audit assignment.

Mitase reads the declared Rust source and Cargo target metadata. The release
smoke does not execute any fixture test body.
