use oreslang_format::format_source;

#[test]
fn byval_formals_round_trip_without_changing_loan_or_binding() {
    for (formal, root) in [
        ("byval Point p", "p"),
        ("rebind byval Point p", "p"),
        ("byval borrow! Point p", "p"),
        ("Point byval", "byval"),
        ("rebind byval borrow! Point p", "p"),
        ("byval byval p", "p"),
    ] {
        let source = format!("fnc read({formal}): u64 {{ return {root}.x; }}");
        let once = format_source(&source).unwrap();
        assert!(once.contains(&format!("read({formal})")), "{once}");
        assert!(once.contains(&format!("return {root}.x;")), "{once}");
        assert_eq!(format_source(&once).unwrap(), once);
    }
}

#[test]
fn conditional_rebind_preserves_imperative_do_and_transfer() {
    let source = "fnc choose_x(u64 flag, rebind byval Point p, byval Point next): u64 {
        if flag eq 1 do
            set p <- next;
        fi
        return p.x;
    }";
    let once = format_source(source).unwrap();
    assert!(once.contains("rebind byval Point p"), "{once}");
    assert!(once.contains("if flag eq 1 do"), "{once}");
    assert!(once.contains("set p <- next;"), "{once}");
    assert_eq!(format_source(&once).unwrap(), once);
}
