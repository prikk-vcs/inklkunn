#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0\0\x10JFIF";
const GIF: &[u8] = b"GIF89a\x01\0\x01\0";
const WEBP: &[u8] = b"RIFF\x24\0\0\0WEBPVP8 ";
const HTML: &[u8] = b"<!doctype html><script>alert(1)</script>";

fn avif(major: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
    let size = 16 + 4 * compatible.len();
    let mut bytes = u32::try_from(size).unwrap().to_be_bytes().to_vec();
    bytes.extend_from_slice(b"ftyp");
    bytes.extend_from_slice(major);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    for brand in compatible {
        bytes.extend_from_slice(*brand);
    }
    bytes.extend_from_slice(b"\0\0\0\x08free");
    bytes
}

#[test]
fn a_raster_image_is_inline_only_when_its_bytes_and_its_name_agree() {
    for (name, bytes, media_type) in [
        ("a.png", PNG, "image/png"),
        ("a.PNG", PNG, "image/png"),
        ("dir/a.jpg", JPEG, "image/jpeg"),
        ("a.jpeg", JPEG, "image/jpeg"),
        ("a.gif", GIF, "image/gif"),
        ("a.webp", WEBP, "image/webp"),
    ] {
        assert_eq!(classify(name, bytes), Served::Image(media_type), "{name}");
    }
    let heif = avif(b"avif", &[]);
    assert_eq!(classify("a.avif", &heif), Served::Image("image/avif"));
    let sequence = avif(b"mif1", &[b"miaf", b"avis"]);
    assert_eq!(
        classify("a.avif", &sequence),
        Served::Image("image/avif"),
        "a compatible brand counts"
    );
    // The name says one thing and the bytes another: a download, whichever is the lie.
    for (name, bytes) in [
        ("a.png", HTML),
        ("a.png", JPEG),
        ("a.jpg", PNG),
        ("a.gif", WEBP),
        ("a.webp", GIF),
        ("a.avif", PNG),
        ("a.png", b"" as &[u8]),
        ("a.png", b"\x89PNG"),
        ("a", PNG),
        ("png", PNG),
        ("a.png.txt", PNG),
    ] {
        assert_eq!(classify(name, bytes), Served::Download, "{name}");
    }
    let not_heif = avif(b"heic", &[b"mif1"]);
    assert_eq!(classify("a.avif", &not_heif), Served::Download);
}

#[test]
fn an_svg_is_inline_under_its_name_alone_and_anything_else_is_a_download() {
    // The sandbox and `nosniff` of every answer are what make it inert; what its bytes are is not asked.
    assert_eq!(
        classify("diagram.svg", b"<svg onload=alert(1)/>"),
        Served::Image("image/svg+xml")
    );
    assert_eq!(
        classify("diagram.SVG", HTML),
        Served::Image("image/svg+xml")
    );
    for name in [
        "a.pdf", "a.txt", "a.html", "a.htm", "a.js", "a.svgz", "a.zip", "a.",
    ] {
        assert_eq!(classify(name, PNG), Served::Download, "{name}");
    }
}

#[test]
fn an_image_name_is_the_one_an_img_shows() {
    for yes in [
        "a.png", "a.JPG", "a.jpeg", "a.gif", "a.webp", "a.avif", "a.svg",
    ] {
        assert!(is_image_name(yes), "{yes}");
    }
    for no in ["a.pdf", "a.bmp", "a", "png", "a.html"] {
        assert!(!is_image_name(no), "{no}");
    }
}

#[test]
fn a_download_name_reaches_the_header_encoded_and_never_raw() {
    assert_eq!(
        content_disposition("plan.pdf"),
        "attachment; filename=\"plan.pdf\"; filename*=UTF-8''plan.pdf"
    );
    // A quote, a backslash and a percent sign cannot end the quoted fallback; a space, a semicolon and a comma are encoded in the
    // starred form.
    let header = content_disposition("a \"b\"; c,\\d%e.zip");
    assert_eq!(
        header,
        "attachment; filename=\"a _b_; c,_d_e.zip\"; filename*=UTF-8''a%20%22b%22%3B%20c%2C%5Cd%25e.zip"
    );
    // A control and a bidirectional character are replaced, in both forms: no line break, and no name that reads backwards.
    let header = content_disposition(
        "a\r\nSet-Cookie: x=1\u{202E}gpj.exe\u{2066}\u{200F}\u{85}\u{2028}.zip",
    );
    assert!(!header.contains(['\r', '\n']), "{header:?}");
    assert!(header.is_ascii(), "{header:?}");
    for bidi in ["%E2%80%AE", "%E2%81%A6", "%E2%80%8F", "%C2%85", "%E2%80%A8"] {
        assert!(!header.contains(bidi), "{bidi} in {header}");
    }
    assert!(
        header.contains("filename=\"a__Set-Cookie: x=1_gpj.exe____.zip\""),
        "{header}"
    );
    // The same name, whatever it holds, is one header value a response may carry.
    for name in [
        "\u{0}\u{1}\u{7f}",
        "日本語.png",
        "\"\"\"\"",
        "a\u{202A}b\u{202C}.txt",
    ] {
        let value = content_disposition(name);
        assert!(
            HeaderValue::from_str(&value).is_ok(),
            "{name:?} gives {value:?}"
        );
        assert!(value.is_ascii() && !value.contains(['\r', '\n']), "{value}");
    }
    assert!(
        content_disposition("日本語.png")
            .contains("filename*=UTF-8''%E6%97%A5%E6%9C%AC%E8%AA%9E.png")
    );
}

#[test]
fn the_name_of_a_file_is_the_last_component_of_its_path() {
    assert_eq!(name_of("a/b/c.png"), "c.png");
    assert_eq!(name_of("c.png"), "c.png");
}
