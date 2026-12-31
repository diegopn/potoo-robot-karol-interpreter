use potoo_robot_karol_interpreter::parse;

#[test]
fn catalogs_are_sorted_by_canonical_name() {
    let program = parse(
        "Anweisung Zebra\n*Anweisung\n\
         Anweisung apfel\n*Anweisung\n\
         Anweisung Birne\n*Anweisung\n\
         Bedingung Zustaendig WAHR *Bedingung\n\
         Bedingung aktiv WAHR *Bedingung\n\
         Programm\nendeProgramm\n",
    )
    .unwrap();
    assert_eq!(program.instruction_names(), ["apfel", "Birne", "Zebra"]);
    assert_eq!(program.condition_names(), ["aktiv", "Zustaendig"]);
}
