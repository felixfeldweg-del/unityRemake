use std::collections::HashSet;

#[derive(Debug, Clone, Default)]
pub struct InputState {
    down: HashSet<String>,
}

impl InputState {
    pub fn press(&mut self, key: &str) {
        self.down.insert(normalize_key(key));
    }

    pub fn release(&mut self, key: &str) {
        self.down.remove(&normalize_key(key));
    }

    pub fn is_down(&self, key: &str) -> bool {
        self.down.contains(&normalize_key(key))
    }

    pub fn clear(&mut self) {
        self.down.clear();
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.down.iter().map(String::as_str)
    }

    pub fn snapshot(&self) -> HashSet<String> {
        self.down.clone()
    }
}

fn normalize_key(key: &str) -> String {
    match key.to_ascii_lowercase().as_str() {
        "space" | "spacebar" => " ".to_string(),
        other => other.to_string(),
    }
}
