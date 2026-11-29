#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;

#[test]
fn a_line_is_logfmt_with_the_level_and_the_event_first() {
    let line = Line::warn("page.read_failed")
        .kind("prikk.timed-out")
        .count("n", 3)
        .word("what", "page");
    assert_eq!(
        line.render_for(None),
        "level=warn event=page.read_failed kind=prikk.timed-out n=3 what=page"
    );
}

#[test]
fn the_wiki_and_the_request_are_named_by_their_ids() {
    let wiki = WikiId::parse("0192f3a0-7b1c-7000-8000-00000000abcd").expect("a uuid");
    let line = Line::info("x.y").wiki(&wiki);
    assert_eq!(
        line.render_for(Some(RequestId(0xabc))),
        "level=info event=x.y wiki=0192f3a0-7b1c-7000-8000-00000000abcd request=0000000000000abc"
    );
}

/// A value that needs it is quoted and escaped: a quote, a backslash, a line break, a space, an `=`, any control character.
#[test]
fn a_value_is_escaped_so_that_it_cannot_make_another_field_or_another_line() {
    assert_eq!(escape("plain.word-1"), "plain.word-1");
    assert_eq!(escape(""), "\"\"");
    assert_eq!(escape("a b"), "\"a b\"");
    assert_eq!(escape("a=b"), "\"a=b\"");
    assert_eq!(escape("say \"hi\""), "\"say \\\"hi\\\"\"");
    assert_eq!(escape("back\\slash"), "\"back\\\\slash\"");
    assert_eq!(escape("one\ntwo\r\n"), "\"one\\ntwo\\r\\n\"");
    assert_eq!(escape("tab\there"), "\"tab\\there\"");
    assert_eq!(escape("bell\u{7}"), "\"bell\\u{7}\"");
    // No escaped value holds a raw line break, whatever it was given.
    for hostile in [
        "a\nlevel=error event=forged",
        "\u{2028}x",
        "x\u{85}y",
        "\"\n\"",
    ] {
        let escaped = escape(hostile);
        assert!(
            !escaped.contains('\n') && !escaped.contains('\r'),
            "{escaped:?}"
        );
    }
}

#[test]
fn the_request_line_names_the_method_the_route_its_status_and_its_time() {
    let line = request_line(
        vocabulary::method::POST,
        "/{slug}/-/proposals/{id}",
        503,
        17,
    )
    .render_for(None);
    assert_eq!(
        line,
        "level=info event=request method=POST route=/{slug}/-/proposals/{id} status=503 ms=17"
    );
    assert!(is_request_line(&line));
    assert!(!is_request_line("level=warn event=request.failed"));
}

/// N-16: the log has a word for each method of a closed set, and **one word, `other`, for every other method**: a client may send any
/// token as its method, and no text of its making reaches a line.
#[test]
fn a_method_is_one_of_the_logs_words_and_any_other_is_other() {
    use axum::http::Method;
    for (method, word) in [
        (Method::GET, "GET"),
        (Method::HEAD, "HEAD"),
        (Method::POST, "POST"),
        (Method::PUT, "PUT"),
        (Method::PATCH, "PATCH"),
        (Method::DELETE, "DELETE"),
        (Method::OPTIONS, "OPTIONS"),
    ] {
        assert_eq!(vocabulary::method::word(&method), word);
    }
    for odd in [
        Method::CONNECT,
        Method::TRACE,
        Method::from_bytes(b"PLANTED-METHOD").expect("a method token"),
        Method::from_bytes(b"get").expect("a method token"),
    ] {
        assert_eq!(vocabulary::method::word(&odd), "other", "{odd}");
    }
}

#[test]
fn request_ids_differ_and_are_sixteen_hex_digits() {
    let a = RequestId::next().to_string();
    let b = RequestId::next().to_string();
    assert_ne!(a, b);
    assert_eq!(a.len(), 16);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()), "{a}");
}

#[tokio::test]
async fn the_request_follows_the_work_onto_a_blocking_thread() {
    assert_eq!(current_request(), None);
    let id = RequestId(0x42);
    let seen = serving(id, async {
        let here = current_request();
        let there = blocking(current_request).await;
        (here, there)
    })
    .await;
    assert_eq!(seen, (Some(id), Some(Some(id))));
    // Outside the request, a blocking thread works for no one.
    assert_eq!(blocking(current_request).await, Some(None));
}

#[test]
fn a_blocking_thread_forgets_the_request_when_the_work_is_done() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .max_blocking_threads(1)
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let id = RequestId(7);
        let first = serving(id, blocking(current_request)).await;
        assert_eq!(first, Some(Some(id)));
        // The one blocking thread is reused: it must not still hold request 7.
        let second = blocking(current_request).await;
        assert_eq!(second, Some(None));
    });
}
