//! Local conversions only. No prices, exchange rates, locale probes or network requests.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quantity {
    Distance,
    Area,
    Volume,
    Mass,
    Time,
    Data,
    Speed,
    Temperature,
}

struct Unit {
    kind: Quantity,
    scale: f64,
    offset: f64,
}

fn unit(name: &str) -> Option<Unit> {
    use Quantity::*;
    let lower = name.to_lowercase();
    let (kind, scale) = match lower.as_str() {
        "mm" | "мм" => (Distance, 0.001),
        "cm" | "см" => (Distance, 0.01),
        "m" | "м" | "meters" | "metres" => (Distance, 1.),
        "km" | "км" | "kilometers" | "kilometres" => (Distance, 1000.),
        "in" | "inch" | "inches" | "дюйм" | "дюйма" | "дюймов" => (Distance, 0.0254),
        "ft" | "foot" | "feet" | "фут" | "фута" | "футов" => (Distance, 0.3048),
        "yd" | "yard" | "yards" | "ярд" => (Distance, 0.9144),
        "mi" | "mile" | "miles" | "миля" | "миль" | "мили" => (Distance, 1609.344),
        "mm²" | "mm2" | "мм²" | "мм2" => (Area, 1e-6),
        "cm²" | "cm2" | "см²" | "см2" => (Area, 1e-4),
        "m²" | "m2" | "м²" | "м2" => (Area, 1.),
        "km²" | "km2" | "км²" | "км2" => (Area, 1e6),
        "ha" | "га" => (Area, 1e4),
        "ft²" | "ft2" => (Area, 0.09290304),
        "ml" | "мл" | "cm3" | "cm³" | "см³" | "см3" => (Volume, 0.001),
        "l" | "л" | "liter" | "liters" | "litres" => (Volume, 1.),
        "m3" | "m³" | "м3" | "м³" => (Volume, 1000.),
        "mg" | "мг" => (Mass, 0.001),
        "g" | "г" | "grams" => (Mass, 1.),
        "kg" | "кг" | "kilograms" => (Mass, 1000.),
        "t" | "т" => (Mass, 1e6),
        "oz" | "ounces" | "унций" => (Mass, 28.349523125),
        "lb" | "lbs" | "pound" | "pounds" | "фунт" | "фунта" | "фунтов" => {
            (Mass, 453.59237)
        }
        "ms" | "мс" => (Time, 0.001),
        "s" | "sec" | "с" | "сек" | "seconds" => (Time, 1.),
        "min" | "мин" | "minutes" => (Time, 60.),
        "h" | "hr" | "hours" | "ч" | "час" | "часа" | "часов" => (Time, 3600.),
        "d" | "days" | "day" | "дн" | "дней" | "сут" => (Time, 86400.),
        "bit" | "bits" | "бит" => (Data, 0.125),
        "kbit" | "кбит" => (Data, 125.),
        "mbit" | "мбит" => (Data, 125_000.),
        "gbit" | "гбит" => (Data, 125_000_000.),
        "b" | "byte" | "bytes" | "б" | "байт" => (Data, 1.),
        "kb" | "кб" => (Data, 1e3),
        "mb" | "мб" => (Data, 1e6),
        "gb" | "гб" => (Data, 1e9),
        "tb" | "тб" => (Data, 1e12),
        "kib" | "киб" => (Data, 1024.),
        "mib" | "миб" => (Data, 1048576.),
        "gib" | "гиб" => (Data, 1073741824.),
        "tib" | "тиб" => (Data, 1099511627776.),
        "m/s" | "м/с" => (Speed, 1.),
        "km/h" | "км/ч" | "kph" | "kmh" => (Speed, 1. / 3.6),
        "mph" | "mi/h" => (Speed, 0.44704),
        "°c" | "c" | "°с" | "℃" | "k" | "к" => (Temperature, 1.),
        "°f" | "f" | "℉" => (Temperature, 5. / 9.),
        _ => return None,
    };
    let scale = if kind == Data && name.ends_with('b') {
        scale / 8.
    } else {
        scale
    };
    // Temperatures use kelvin as their intermediate unit.
    let offset = match lower.as_str() {
        "°c" | "c" | "°с" | "℃" => 273.15,
        "°f" | "f" | "℉" => 459.67 * scale,
        _ => 0.,
    };
    Some(Unit {
        kind,
        scale,
        offset,
    })
}

fn render(value: f64) -> String {
    if value == 0. {
        "0".to_owned()
    } else if !(1e-6..1e15).contains(&value.abs()) {
        let raw = format!("{value:.8e}");
        let (mantissa, exp) = raw.split_once('e').expect("scientific notation");
        format!(
            "{}e{exp}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        )
    } else {
        format!("{value:.8}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub(super) fn convert(input: &str) -> Option<String> {
    if input.len() > 256 {
        return None;
    }
    let input = input.trim();
    let n = input
        .bytes()
        .take_while(|b| b.is_ascii_digit() || b"-,.+".contains(b))
        .count();
    let (number, tail) = input.split_at(n);
    let value: f64 = number.replace(',', ".").parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let parts = tail.replace("->", "→").replace(['=', '→'], " → ");
    let mut words = parts.split_whitespace();
    let from = unit(words.next()?)?;
    if !matches!(
        words.next()?.to_lowercase().as_str(),
        "to" | "in" | "в" | "→"
    ) {
        return None;
    }
    let label = words.next()?;
    let to = unit(label)?;
    if words.next().is_some() || from.kind != to.kind {
        return None;
    }
    let base = value * from.scale + from.offset;
    if from.kind == Quantity::Temperature && base < -1e-10 {
        return None;
    }
    let mut result = (base - to.offset) / to.scale;
    if !result.is_finite() {
        return None;
    }
    if from.kind == Quantity::Temperature && result.abs() < 1e-10 {
        result = 0.;
    }
    Some(format!("{} {label}", render(result)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_units_and_decimal_commas() {
        for (query, expected) in [
            ("2,54 см в дюйм", "1 дюйм"),
            ("12,5кг В г", "12500 г"),
            ("2h in min", "120 min"),
            ("1 mi to km", "1.609344 km"),
            ("1 м² = см2", "10000 см2"),
            ("1 м3→л", "1000 л"),
            ("72 км/ч в м/с", "20 м/с"),
            ("3.5 in to mm", "88.9 mm"),
        ] {
            assert_eq!(convert(query).as_deref(), Some(expected), "{query}");
        }
    }

    #[test]
    fn decimal_and_binary_and_small_values() {
        assert_eq!(convert("1 GB to MB").as_deref(), Some("1000 MB"));
        assert_eq!(convert("1 GiB в MiB").as_deref(), Some("1024 MiB"));
        assert_eq!(convert("8 Mb to MB").as_deref(), Some("1 MB"));
        assert_eq!(convert("1 МБ в Мбит").as_deref(), Some("8 Мбит"));
        assert_eq!(convert("1 B to bits").as_deref(), Some("8 bits"));
        assert_eq!(convert("1 B to GB").as_deref(), Some("1e-9 GB"));
    }

    #[test]
    fn temperatures_are_affine_and_bounded() {
        assert_eq!(convert("32°F -> °C").as_deref(), Some("0 °C"));
        assert_eq!(convert("-40 °C to °F").as_deref(), Some("-40 °F"));
        assert_eq!(convert("0 K в °С").as_deref(), Some("-273.15 °С"));
        assert_eq!(convert("-273.15 C in K").as_deref(), Some("0 K"));
        assert_eq!(convert("-273.16 C in K"), None);
    }

    #[test]
    fn mixed_or_partial_queries_do_not_replace_search() {
        for q in [
            "",
            "π",
            "1+2",
            "1 km to кг",
            "1m",
            "1 mi to",
            "3.1.4 cm to m",
            "12 s + 3 s",
            "1 GBP to USD",
            "NaN kg in g",
            "12 km to mi extra",
            "01:00",
        ] {
            assert_eq!(convert(q), None, "{q}");
        }
        assert_eq!(convert(&format!("{} km to m", "9".repeat(257))), None);
    }
}
