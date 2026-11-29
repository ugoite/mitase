pub fn rust_feature_impl() -> &'static str {
    "rust-only example"
}

#[cfg(test)]
mod tests {
    #[test]
    fn rust_requirement_test() {
        assert_eq!(super::rust_feature_impl(), "rust-only example");
    }
}
