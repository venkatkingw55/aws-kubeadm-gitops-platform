pub mod dto;
pub mod error;
pub mod events;
pub mod health;
pub mod jwt;
pub mod nats;

pub fn load_dotenv() {
    let _ = dotenvy_load(".env");
    let _ = dotenvy_load("../.env");
    let _ = dotenvy_load("../../.env");
}

fn dotenvy_load(path: &str) -> Result<(), ()> {
    dotenvy::from_filename(path).map(|_| ()).map_err(|_| ())
}

pub fn redis_with_db(base: &str, db: u8) -> String {
    let trimmed = base.trim_end_matches('/');
    let scheme = trimmed.find("://").map(|i| i + 3).unwrap_or(0);
    let base = match trimmed.rfind('/') {
        Some(index) if index >= scheme => {
            let tail = &trimmed[index + 1..];
            if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
                &trimmed[..index]
            } else {
                trimmed
            }
        }
        _ => trimmed,
    };
    format!("{base}/{db}")
}

pub fn required(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("missing env {name}"))
}

#[cfg(test)]
mod tests {
    use super::redis_with_db;

    #[test]
    fn redis_url_selects_a_logical_database() {
        assert_eq!(
            redis_with_db("redis://127.0.0.1:6379", 1),
            "redis://127.0.0.1:6379/1"
        );
        assert_eq!(
            redis_with_db("redis://127.0.0.1:6379/0", 2),
            "redis://127.0.0.1:6379/2"
        );
        assert_eq!(
            redis_with_db("redis://user:pass@cache.internal:6379/9", 2),
            "redis://user:pass@cache.internal:6379/2"
        );
    }
}
