use durparse::{format_duration, parse_duration};

#[test]
fn parse_cases() {
    assert_eq!(parse_duration("1h30m"), Ok(5400));
    assert_eq!(parse_duration("2d4h"), Ok(187200));
    assert_eq!(parse_duration("45s"), Ok(45));
    assert_eq!(parse_duration(" 3 M 20 S "), Ok(200));
    assert_eq!(parse_duration("1D1H1M1S"), Ok(90061));
    assert_eq!(parse_duration(""), Ok(0));
    assert_eq!(parse_duration("   "), Ok(0));
    assert_eq!(parse_duration("0s"), Ok(0));
    assert_eq!(parse_duration("1h1h"), Ok(7200));
    assert_eq!(parse_duration("1 h"), Ok(3600));
    assert_eq!(parse_duration("10m5s20m"), Ok(1805));
    assert!(parse_duration("1h30").is_err());
    assert!(parse_duration("1x").is_err());
    assert!(parse_duration("h1").is_err());
    assert!(parse_duration("1h-2m").is_err());
    assert!(parse_duration("-1s").is_err());
    assert!(parse_duration("1.5h").is_err());
    assert!(parse_duration("1h 2").is_err());
}

#[test]
fn format_cases() {
    assert_eq!(format_duration(0), Ok("0s".to_string()));
    assert_eq!(format_duration(59), Ok("59s".to_string()));
    assert_eq!(format_duration(60), Ok("1m".to_string()));
    assert_eq!(format_duration(3600), Ok("1h".to_string()));
    assert_eq!(format_duration(86400), Ok("1d".to_string()));
    assert_eq!(format_duration(90061), Ok("1d1h1m1s".to_string()));
    assert_eq!(format_duration(3661), Ok("1h1m1s".to_string()));
    assert!(format_duration(-1).is_err());
}
