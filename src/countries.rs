pub struct Country {
    pub name: &'static str,
    pub iso: &'static str,
    pub prefix: &'static str,
}

pub fn countries() -> Vec<Country> {
    let mut list = include_str!(concat!(env!("OUT_DIR"), "/countries.tsv"))
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            Country {
                name: fields.next().unwrap(),
                iso: fields.next().unwrap(),
                prefix: fields.next().unwrap(),
            }
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|item| item.name);
    list
}

impl Country {
    pub fn matches(&self, query: &str) -> bool {
        let term = query.trim().to_lowercase();
        self.name
            .to_lowercase()
            .split_whitespace()
            .any(|word| word.starts_with(&term))
            || self.iso.eq_ignore_ascii_case(&term)
            || self.prefix.starts_with(term.trim_start_matches('+'))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_country_codes() {
        let list = super::countries();
        assert!(list.len() >= 231);
        assert!(
            list.iter()
                .any(|c| c.iso == "GB" && c.matches("king") && c.matches("+44"))
        );
        assert!(list.iter().any(|c| c.iso == "RU" && c.matches("rus")));
    }
}
