//! Numbers as words, in the two languages that are told by their sounds.

const ES: [&str; 30] = [
    "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete", "dieciocho", "diecinueve",
    "veinte", "veintiuno", "veintidós", "veintitrés", "veinticuatro", "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve",
];
const ES_TENS: [&str; 10] = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
const ES_HUNDREDS: [&str; 10] = ["", "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos", "setecientos", "ochocientos", "novecientos"];
const EN: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const EN_TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

pub fn spanish(n: u64) -> String {
    // "uno" loses its end before a noun: "veintiún mil".
    let short = |n: u64| {
        let s = spanish(n);
        match s.strip_suffix("veintiuno") {
            Some(start) => format!("{start}veintiún"),
            None => s.strip_suffix("uno").map(|x| format!("{x}un")).unwrap_or(s),
        }
    };
    let rest = |n: u64| if n == 0 { String::new() } else { format!(" {}", spanish(n)) };
    match n {
        0..=29 => ES[n as usize].into(),
        30..=99 if n % 10 == 0 => ES_TENS[n as usize / 10].into(),
        30..=99 => format!("{} y {}", ES_TENS[n as usize / 10], ES[n as usize % 10]),
        100 => "cien".into(),
        101..=999 => format!("{}{}", ES_HUNDREDS[n as usize / 100], rest(n % 100)),
        1000..=1999 => format!("mil{}", rest(n % 1000)),
        2000..=999_999 => format!("{} mil{}", short(n / 1000), rest(n % 1000)),
        1_000_000..=1_999_999 => format!("un millón{}", rest(n % 1_000_000)),
        2_000_000..=999_999_999_999 => format!("{} millones{}", short(n / 1_000_000), rest(n % 1_000_000)),
        _ => digits(n, &ES),
    }
}

pub fn english(n: u64) -> String {
    let rest = |n: u64| if n == 0 { String::new() } else { format!(" {}", english(n)) };
    match n {
        0..=19 => EN[n as usize].into(),
        20..=99 => format!("{}{}", EN_TENS[n as usize / 10], rest(n % 10)),
        100..=999 => format!("{} hundred{}", EN[n as usize / 100], rest(n % 100)),
        1000..=999_999 => format!("{} thousand{}", english(n / 1000), rest(n % 1000)),
        1_000_000..=999_999_999 => format!("{} million{}", english(n / 1_000_000), rest(n % 1_000_000)),
        1_000_000_000..=999_999_999_999 => format!("{} billion{}", english(n / 1_000_000_000), rest(n % 1_000_000_000)),
        _ => digits(n, &EN),
    }
}

/// "1984" as a year: "nineteen eighty four".
fn year(n: u64) -> Option<String> {
    let (a, b) = (n / 100, n % 100);
    ((1100..=1999).contains(&n) || (2010..=2099).contains(&n)).then(|| match b {
        0 => format!("{} hundred", english(a)),
        1..=9 => format!("{} oh {}", english(a), english(b)),
        _ => format!("{} {}", english(a), english(b)),
    })
}

fn digits(n: u64, names: &[&str]) -> String {
    n.to_string().bytes().map(|d| names[usize::from(d - b'0')]).collect::<Vec<_>>().join(" ")
}

fn english_ordinal(n: u64) -> String {
    let s = english(n);
    let (start, last) = s.rsplit_once(' ').map_or(("", s.as_str()), |(a, b)| (a, b));
    let last = match last {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        l => l.strip_suffix('y').map_or_else(|| format!("{l}th"), |t| format!("{t}ieth")),
    };
    format!("{start} {last}").trim_start().into()
}

/// "XIV" → 14. One letter alone is more often a letter, or "I".
fn roman(word: &str) -> Option<u64> {
    if !(2..=9).contains(&word.len()) {
        return None;
    }
    let value = |c| Some(match c { 'I' => 1, 'V' => 5, 'X' => 10, 'L' => 50, 'C' => 100, 'D' => 500, 'M' => 1000, _ => return None });
    let values = word.chars().map(value).collect::<Option<Vec<u64>>>()?;
    let n = values.iter().enumerate().fold(0i64, |n, (i, &v)| n + if values.get(i + 1).is_some_and(|&w| w > v) { -(v as i64) } else { v as i64 });
    // Only if it is how that number is written: not "IC", nor "MIX".
    let mut left = u64::try_from(n).ok()?;
    let mut again = String::new();
    for (v, s) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while left >= v {
            again.push_str(s);
            left -= v;
        }
    }
    (again == word && !["MIX", "DI", "MI", "LI", "CD", "DC", "MC", "MD", "CV", "DVI", "CC", "MM", "CL", "ML"].contains(&word)).then_some(n as u64)
}

/// The text with its numbers told in words.
pub fn spell(text: &str, english_text: bool) -> String {
    let say = if english_text { english } else { spanish };
    let mut out = String::with_capacity(text.len() + 16);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let same = |test: fn(char) -> bool| chars[i..].iter().take_while(|&&c| test(c)).count();
        if c.is_ascii_digit() {
            let mut end = i + same(|c| c.is_ascii_digit());
            let mut number: String = chars[i..end].iter().collect();
            // Thousands: "1,000" in English; "1.000" and "1 000" in Spanish.
            let mark = if english_text { ',' } else { '.' };
            while number.len() <= 12 && chars.get(end) == Some(&mark) && chars[end + 1..].iter().take_while(|c| c.is_ascii_digit()).count() == 3 && end - i <= 11 {
                number.extend(&chars[end + 1..end + 4]);
                end += 4;
            }
            let plain = number.len() == end - i;
            let Ok(n) = number.parse::<u64>() else {
                out.extend(number.chars().flat_map(|d| format!("{} ", say(u64::from(d) - 48)).chars().collect::<Vec<_>>()));
                i = end;
                continue;
            };
            let after: String = chars[end..].iter().take(2).collect::<String>().to_lowercase();
            let alone = !chars.get(end + 2).is_some_and(|c| c.is_alphanumeric());
            if english_text && alone && ["st", "nd", "rd", "th"].contains(&after.as_str()) {
                out.push_str(&english_ordinal(n));
                end += 2;
            } else if english_text && plain && number.len() == 4 {
                out.push_str(&year(n).unwrap_or_else(|| english(n)));
            } else {
                out.push_str(&say(n));
            }
            let next_digit = chars.get(end + 1).is_some_and(|c| c.is_ascii_digit());
            match chars.get(end) {
                Some('.' | ',') if next_digit => {
                    out.push_str(if english_text { " point " } else if chars[end] == ',' { " coma " } else { " punto " });
                    end += 1;
                }
                // "11:45" without a stop in the middle.
                Some(':') if next_digit => {
                    out.push(' ');
                    end += 1;
                }
                Some('%') => {
                    out.push_str(if english_text { " percent" } else { " por ciento" });
                    end += 1;
                }
                Some('º' | 'ª' | '°') => end += 1,
                Some(c) if c.is_alphabetic() => out.push(' '),
                _ => {}
            }
            i = end;
        } else if c.is_alphabetic() {
            let end = i + same(char::is_alphanumeric);
            let word: String = chars[i..end].iter().collect();
            match roman(&word) {
                Some(n) => out.push_str(&say(n)),
                None => out.push_str(&word),
            }
            i = end;
        } else {
            match c {
                '&' => out.push_str(if english_text { " and " } else { " y " }),
                '$' | '€' | '£' => {}
                c => out.push(c),
            }
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_words() {
        for (n, es, en) in [
            (0, "cero", "zero"),
            (21, "veintiuno", "twenty one"),
            (45, "cuarenta y cinco", "forty five"),
            (100, "cien", "one hundred"),
            (1605, "mil seiscientos cinco", "one thousand six hundred five"),
            (21_000, "veintiún mil", "twenty one thousand"),
            (31_500, "treinta y un mil quinientos", "thirty one thousand five hundred"),
            (2_000_001, "dos millones uno", "two million one"),
        ] {
            assert_eq!((spanish(n).as_str(), english(n).as_str()), (es, en));
        }
    }

    #[test]
    fn inside_a_text() {
        assert_eq!(spell("Dieron las 11:45 del siglo XIX.", false), "Dieron las once cuarenta y cinco del siglo diecinueve.");
        assert_eq!(spell("Costó 1.500 € y 3,5 más, el 20%.", false), "Costó mil quinientos  y tres coma cinco más, el veinte por ciento.");
        assert_eq!(spell("In 1984, the 21st of 1,000 cats.", true), "In nineteen eighty four, the twenty first of one thousand cats.");
        assert_eq!(spell("MIX de CD y Luis XIV", false), "MIX de CD y Luis catorce");
        assert_eq!(spell("99999999999999999999", true).split_whitespace().count(), 20);
        assert_eq!(spell("5", false), "cinco");
    }
}
