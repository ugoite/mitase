pub fn add(left: u32, right: u32) -> u32 {
    left + right
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn tokio_add() {
        assert_eq!(super::add(2, 3), 5);
    }
}
