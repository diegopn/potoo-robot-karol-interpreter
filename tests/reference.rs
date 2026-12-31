use std::collections::HashMap;
use std::{fs, time::SystemTime};

use potoo_robot_karol_interpreter::{
    Color, Direction, FilesystemResolver, Host, Position, RunError, SourceFile, SourceResolver,
    World, WorldEvent, parse, parse_with_resolver, run, run_with_resolver,
};

#[derive(Default)]
struct TestHost {
    world: World,
    events: Vec<WorldEvent>,
}

impl TestHost {
    fn new(width: u32, length: u32, height: u32) -> Self {
        Self {
            world: World::new(width, length, height).expect("valid reference world"),
            events: Vec::new(),
        }
    }
}

impl Host for TestHost {
    fn world(&self) -> &World {
        &self.world
    }

    fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    fn on_event(&mut self, event: WorldEvent) {
        self.events.push(event);
    }
}

#[test]
fn direction_rotation_and_localized_names_keep_their_orientation() {
    let cycle = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];

    for (index, direction) in cycle.iter().copied().enumerate() {
        assert_eq!(direction.right(), cycle[(index + 1) % cycle.len()]);
        assert_eq!(
            direction.left(),
            cycle[(index + cycle.len() - 1) % cycle.len()]
        );
        assert_eq!(direction.opposite(), cycle[(index + 2) % cycle.len()]);
    }
    assert_eq!(Direction::from_name("Norden"), Some(Direction::North));
    assert_eq!(Direction::from_name("Süden"), Some(Direction::South));
    assert_eq!(Color::from_name("Grün"), Some(Color::Green));
    assert_eq!(Color::Green.name(), "grün");
}

#[test]
fn rejected_world_mutations_leave_robot_and_bricks_unchanged() {
    let mut world = World::new(3, 3, 2).expect("valid dimensions");
    world
        .set_bricks(2, 1, vec![Color::Blue])
        .expect("a one-brick stack fits the cell");
    let position = world.robot_position();
    let bricks = world.bricks_at(2, 1).to_vec();

    assert!(world.set_robot(4, 1, Direction::North).is_err());
    assert!(world.set_bricks(2, 1, vec![Color::Red; 3]).is_err());
    assert_eq!(world.robot_position(), position);
    assert_eq!(world.bricks_at(2, 1), bricks);
}

#[test]
fn instructions_world_changes_events_and_termination_follow_the_reference() {
    let mut host = TestHost::new(6, 6, 5);
    let source = r#"
Programm
    Karol.Schritt(2)
    LinksDrehen()
    Schritt
    RechtsDrehen
    Hinlegen
    Hinlegen(2)
    Hinlegen(blau)
    MarkeSetzen
    MarkeSetzen(schwarz)
    MarkeLöschen
    Warten
    Warten(25)
    Ton
    Beenden
    Ton
endeProgramm
"#;

    run(source, &mut host).expect("reference instructions should execute");

    assert_eq!(host.world.robot_position(), Position { x: 3, y: 2, z: 0 });
    assert_eq!(host.world.direction(), Direction::East);
    assert_eq!(
        host.world.bricks_at(4, 2),
        &[Color::Red, Color::Red, Color::Red, Color::Blue]
    );
    assert_eq!(host.world.mark_at(3, 2), None);
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        1
    );
    assert!(
        host.events
            .contains(&WorldEvent::Waited { milliseconds: 1000 })
    );
    assert!(
        host.events
            .contains(&WorldEvent::Waited { milliseconds: 25 })
    );
    assert_eq!(host.events.last(), Some(&WorldEvent::ProgramEnded));
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::BrickPlaced { .. }))
            .count(),
        4
    );
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::MarkSet { .. }))
            .count(),
        2
    );
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::MarkCleared { .. }))
            .count(),
        1
    );
}

#[test]
fn colored_brick_stacks_pick_up_the_top_and_marks_accept_each_reference_color() {
    let mut host = TestHost::new(5, 5, 5);
    let source = r#"
Programm
    Hinlegen(gelb)
    Hinlegen(grün)
    Hinlegen(blau)
    Aufheben(2)
    MarkeSetzen(rot)
    MarkeSetzen(grün)
    MarkeSetzen(schwarz)
    MarkeLöschen
endeProgramm
"#;

    run(source, &mut host).expect("colored brick and mark operations should run");

    assert_eq!(host.world.bricks_at(2, 1), &[Color::Yellow]);
    assert_eq!(host.world.backpack_count(), None);
    assert_eq!(host.world.mark_at(1, 1), None);
    assert!(host.events.contains(&WorldEvent::BrickPickedUp {
        position: Position { x: 2, y: 1, z: 2 },
        color: Color::Blue,
    }));
    assert!(host.events.contains(&WorldEvent::BrickPickedUp {
        position: Position { x: 2, y: 1, z: 1 },
        color: Color::Green,
    }));
    assert!(host.events.contains(&WorldEvent::MarkSet {
        position: Position { x: 1, y: 1, z: 0 },
        color: Color::Red,
    }));
    assert!(host.events.contains(&WorldEvent::MarkSet {
        position: Position { x: 1, y: 1, z: 0 },
        color: Color::Green,
    }));
    assert!(host.events.contains(&WorldEvent::MarkSet {
        position: Position { x: 1, y: 1, z: 0 },
        color: Color::Black,
    }));
}

#[test]
fn built_in_conditions_cover_walls_bricks_marks_directions_and_backpack() {
    let mut host = TestHost::new(5, 5, 5);
    host.world
        .set_robot(2, 2, Direction::East)
        .expect("robot position is in bounds");
    host.world
        .set_bricks(3, 2, vec![Color::Red, Color::Blue])
        .expect("colored brick stack is valid");
    host.world
        .set_mark(2, 2, Some(Color::Black))
        .expect("black is a valid mark color");
    host.world
        .set_backpack(Some(2), Some(3))
        .expect("finite backpack is valid");
    let source = r#"
Programm
    wenn IstWand dann Ton endewenn
    wenn NichtIstWand dann Ton endewenn
    wenn IstZiegel dann Ton endewenn
    wenn IstZiegel(2) dann Ton endewenn
    wenn IstZiegel(1) dann Ton endewenn
    wenn IstZiegel(rot) dann Ton endewenn
    wenn IstZiegel(gelb) dann Ton endewenn
    wenn NichtIstZiegel(gelb) dann Ton endewenn
    wenn NichtIstZiegel(2) dann Ton endewenn
    wenn IstMarke dann Ton endewenn
    wenn IstMarke(schwarz) dann Ton endewenn
    wenn NichtIstMarke(rot) dann Ton endewenn
    wenn NichtIstMarke(schwarz) dann Ton endewenn
    wenn IstNorden dann Ton endewenn
    wenn NICHT IstNorden dann Ton endewenn
    wenn IstOsten dann Ton endewenn
    wenn IstSüden dann Ton endewenn
    wenn IstWesten dann Ton endewenn
    wenn IstVoll dann Ton endewenn
    wenn NichtIstVoll dann Ton endewenn
    wenn IstLeer dann Ton endewenn
    wenn NichtIstLeer dann Ton endewenn
    wenn HatZiegel dann Ton endewenn
    wenn HatZiegel(2) dann Ton endewenn
    wenn HatZiegel(1) dann Ton endewenn
    wenn NichtHatZiegel(1) dann Ton endewenn
endeProgramm
"#;

    run(source, &mut host).expect("built-in conditions should execute");

    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        15
    );
}

#[test]
fn counted_pretest_posttest_and_infinite_loops_obey_their_exit_conditions() {
    let mut host = TestHost::new(5, 5, 5);
    let source = r#"
wiederhole 2 mal Ton endewiederhole
wiederhole solange NICHT IstWand Schritt endewiederhole
"#;

    run(source, &mut host).expect("counted and pre-test loops should execute");
    assert_eq!(host.world.robot_position(), Position { x: 5, y: 1, z: 0 });
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        2
    );

    let mut while_host = TestHost::new(4, 4, 4);
    run(
        "wiederhole Hinlegen endewiederhole solange NICHT IstZiegel(3)",
        &mut while_host,
    )
    .expect("post-test solange loop should execute through its first check");
    assert_eq!(while_host.world.brick_count_at(2, 1), 3);

    let mut until_host = TestHost::new(4, 4, 4);
    run(
        "wiederhole Hinlegen endewiederhole bis IstZiegel(2)",
        &mut until_host,
    )
    .expect("post-test bis loop should stop when its condition becomes true");
    assert_eq!(until_host.world.brick_count_at(2, 1), 2);

    let mut forever_host = TestHost::new(2, 2, 2);
    run(
        "wiederhole immer Ton Beenden endewiederhole Ton",
        &mut forever_host,
    )
    .expect("Beenden should stop an infinite loop");
    assert_eq!(
        forever_host
            .events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        1
    );
    assert_eq!(forever_host.events.last(), Some(&WorldEvent::ProgramEnded));
}

#[test]
fn recursive_instructions_condition_routines_parameters_and_speed_scope_work() {
    let mut host = TestHost::new(5, 5, 5);
    let source = r#"
Anweisung Stapeln(Anzahl)
    wenn NichtIstZiegel(Anzahl) dann
        Hinlegen
        Stapeln(Anzahl)
    endewenn
*Anweisung

Bedingung Ziel(Anzahl)
    wenn IstZiegel(Anzahl) dann
        WAHR
    sonst
        FALSCH
    endewenn
*Bedingung

Anweisung SchnellRoutine
    Schnell
*Methode

Programm
    sTaPeLn(3)
    wenn zIeL(3) dann Ton sonst Beenden endewenn
    sChNeLlRoUtInE()
    Langsam
*Programm
"#;

    run(source, &mut host).expect("routines and recursive calls should execute");

    assert_eq!(host.world.brick_count_at(2, 1), 3);
    assert!(
        !host.world.is_fast(),
        "a routine's speed change is scoped to that routine"
    );
    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        1
    );
    assert_eq!(
        host.events
            .iter()
            .filter_map(|event| match event {
                WorldEvent::SpeedChanged { fast } => Some(*fast),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![true, false, false]
    );
}

#[test]
fn custom_conditions_can_call_instructions_and_starred_closers_and_comments_parse() {
    let source = r#"
{ A multiline
  library-style comment. }
Bedingung Ready
    Schnell
    Ton; WAHR; FALSCH; WAHR
*Bedingung
Programm
    wiederhole 2 mal
        wenn rEaDy dann Ton *Wenn
    *Wiederhole
*Programm
"#;
    let mut host = TestHost::new(3, 3, 3);

    run(source, &mut host).expect("starred closers and condition side effects should work");

    assert_eq!(
        host.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        4
    );
    assert!(!host.world.is_fast());
    assert_eq!(
        host.events
            .iter()
            .filter_map(|event| match event {
                WorldEvent::SpeedChanged { fast } => Some(*fast),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![true, false, true, false]
    );
}

struct MemoryResolver(HashMap<String, String>);

impl SourceResolver for MemoryResolver {
    fn resolve(&mut self, including: &str, requested: &str) -> Result<SourceFile, String> {
        self.0
            .get(requested)
            .cloned()
            .map(|contents| SourceFile {
                identifier: format!("{including}/{requested}"),
                contents,
            })
            .ok_or_else(|| format!("missing test library: {requested}"))
    }
}

#[test]
fn imports_merge_instruction_and_condition_libraries_and_report_resolution_errors() {
    let mut resolver = MemoryResolver(HashMap::from([(
        "library.karol".to_owned(),
        r#"
Anweisung Zwei
    Hinlegen(2)
*Anweisung
Bedingung MehrAlsEins
    wenn IstZiegel(2) dann WAHR sonst FALSCH endewenn
*Bedingung
"#
        .to_owned(),
    )]));
    let mut host = TestHost::new(4, 4, 4);
    let source = r#"
Einfügen "library.karol"
*Einfügen
Programm
    Zwei
    wenn MehrAlsEins dann Ton endewenn
endeProgramm
"#;

    run_with_resolver(source, "main.karol", &mut resolver, &mut host)
        .expect("imported instruction and condition should resolve");
    assert_eq!(host.world.brick_count_at(2, 1), 2);
    assert!(host.events.contains(&WorldEvent::Tone));

    let mut missing = MemoryResolver(HashMap::new());
    assert!(matches!(
        parse_with_resolver("Einfügen missing.karol endeEinfügen", "main.karol", &mut missing),
        Err(diagnostics) if diagnostics.iter().any(|diagnostic| diagnostic.message.contains("missing test library"))
    ));
}

#[test]
fn filesystem_imports_resolve_relative_to_the_including_source() {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("system clock is after the Unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "potoo-robot-karol-resolver-{}-{nonce}",
        std::process::id()
    ));
    let library_dir = root.join("libraries");
    fs::create_dir_all(&library_dir).expect("temporary library directory should be created");
    fs::write(
        library_dir.join("routines.karol"),
        "Anweisung GoTwo\n    Schritt(2)\n*Anweisung\n",
    )
    .expect("temporary library should be written");
    let source_path = root.join("main.karol");
    let source = r#"
Einfügen "libraries/routines.karol" endeEinfügen
Programm
    GoTwo
endeProgramm
"#;
    let mut resolver = FilesystemResolver;
    let mut host = TestHost::new(5, 5, 5);

    let result = run_with_resolver(
        source,
        source_path.to_str().expect("temporary path is valid UTF-8"),
        &mut resolver,
        &mut host,
    );
    fs::remove_dir_all(&root).expect("temporary source tree should be removed");
    result.expect("relative library import should resolve and run");

    assert_eq!(host.world.robot_position(), Position { x: 3, y: 1, z: 0 });
}

#[test]
fn wall_conditions_include_walls_cuboids_and_unclimbable_brick_stacks() {
    let mut interior_wall = World::new(5, 5, 5).expect("valid world");
    interior_wall
        .set_robot(2, 2, Direction::East)
        .expect("robot position is in bounds");
    interior_wall
        .add_wall(2, 2, Direction::East)
        .expect("interior wall is valid");

    let mut cuboid = World::new(5, 5, 5).expect("valid world");
    cuboid
        .set_robot(2, 2, Direction::East)
        .expect("robot position is in bounds");
    cuboid
        .set_cuboid(3, 2, true)
        .expect("cuboid can occupy the next cell");

    let mut high_stack = World::new(5, 5, 5).expect("valid world");
    high_stack
        .set_robot(2, 2, Direction::East)
        .expect("robot position is in bounds");
    high_stack
        .set_bricks(3, 2, vec![Color::Red, Color::Blue])
        .expect("stack is valid");

    assert!(!high_stack.front_is_wall());
    let mut blocked = TestHost {
        world: high_stack,
        events: Vec::new(),
    };
    assert!(run("Schritt", &mut blocked).is_err());
    for world in [interior_wall, cuboid] {
        let mut host = TestHost {
            world,
            events: Vec::new(),
        };
        run(
            "wenn IstWand dann Ton sonst Beenden endewenn\nwenn NichtIstWand dann Ton endewenn",
            &mut host,
        )
        .expect("wall conditions should prevent a step and allow Beenden");
        assert_eq!(host.events, vec![WorldEvent::Tone]);
    }
}

#[test]
fn three_dimensional_world_handles_jump_height_walls_cuboids_and_invalid_states() {
    let mut world = World::new(5, 5, 5).expect("valid dimensions");
    assert!(World::new(0, 5, 5).is_err());
    assert!(World::new(1001, 1000, 1).is_err());
    world
        .set_bricks(2, 1, vec![Color::Red, Color::Blue])
        .expect("stack fits the world height");
    assert!(!world.front_is_wall(), "a tall stack is not a wall");
    world.set_maximum_jump_height(2);
    assert!(!world.front_is_wall());
    let mut host = TestHost {
        world,
        events: Vec::new(),
    };
    run("Schritt", &mut host).expect("configured two-level jump should succeed");
    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1, z: 2 });
    host.world
        .add_wall(2, 1, Direction::East)
        .expect("interior wall is valid");
    assert!(host.world.front_is_wall());
    assert!(run("Schritt", &mut host).is_err());
    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1, z: 2 });

    host.world
        .set_cuboid(4, 1, true)
        .expect("unoccupied cell can contain a cuboid");
    assert!(host.world.has_cuboid(4, 1));
    assert!(host.world.set_robot(4, 1, Direction::West).is_err());
    assert!(host.world.set_bricks(4, 1, vec![Color::Red]).is_err());
    assert!(host.world.set_bricks(5, 5, vec![Color::Red; 6]).is_err());
    assert!(host.world.set_bricks(5, 5, vec![Color::Black]).is_err());
}

#[test]
fn borrowed_world_iterators_keep_sorted_order_and_stack_contents() {
    let mut world = World::new(4, 4, 4).expect("valid world");
    world
        .set_bricks(3, 1, vec![Color::Red, Color::Blue])
        .expect("stack is valid");
    world
        .set_bricks(2, 1, vec![Color::Yellow])
        .expect("stack is valid");
    world
        .set_bricks(1, 2, vec![Color::Green])
        .expect("stack is valid");
    world
        .set_mark(4, 3, Some(Color::Blue))
        .expect("mark is in bounds");
    world
        .set_mark(2, 1, Some(Color::Yellow))
        .expect("mark is in bounds");
    world.set_cuboid(1, 4, true).expect("cuboid is valid");
    world.set_cuboid(4, 1, true).expect("cuboid is valid");

    let stacks = world
        .brick_stacks_iter()
        .map(|(x, y, colors)| ((x, y), colors.to_vec()))
        .collect::<Vec<_>>();
    assert_eq!(
        stacks,
        vec![
            ((2, 1), vec![Color::Yellow]),
            ((3, 1), vec![Color::Red, Color::Blue]),
            ((1, 2), vec![Color::Green]),
        ]
    );
    assert_eq!(
        world.marks_iter().collect::<Vec<_>>(),
        vec![(2, 1, Color::Yellow), (4, 3, Color::Blue)]
    );
    assert_eq!(
        world.cuboids_iter().collect::<Vec<_>>(),
        vec![(4, 1), (1, 4)]
    );
}

#[test]
fn monitored_inventory_enforces_supply_capacity_and_condition_availability() {
    let mut host = TestHost::new(4, 4, 4);
    host.world
        .set_backpack(Some(1), Some(1))
        .expect("tracked one-brick backpack");
    run("Hinlegen", &mut host).expect("one available brick can be placed");
    assert_eq!(host.world.backpack_count(), Some(0));
    assert!(
        run("Hinlegen", &mut host).is_err(),
        "empty bag cannot place another brick"
    );
    assert_eq!(host.world.brick_count_at(2, 1), 1);

    let mut full = TestHost::new(4, 4, 4);
    full.world
        .set_backpack(Some(1), Some(1))
        .expect("tracked full backpack");
    full.world
        .set_bricks(2, 1, vec![Color::Green])
        .expect("initial stack is valid");
    assert!(
        run("Aufheben", &mut full).is_err(),
        "full bag rejects pickup"
    );
    assert_eq!(
        full.world.bricks_at(2, 1),
        &[Color::Green],
        "failed pickup preserves the stack"
    );
    assert_eq!(full.world.backpack_count(), Some(1));

    let mut unmonitored = TestHost::new(4, 4, 4);
    unmonitored.world.set_backpack_monitoring(false);
    unmonitored
        .world
        .set_backpack(Some(0), Some(0))
        .expect("zero capacity is valid");
    run("Hinlegen", &mut unmonitored).expect("unmonitored brick handling is unlimited");
    assert!(matches!(
        run("wenn IstVoll dann Ton endewenn", &mut unmonitored),
        Err(RunError::Runtime(_))
    ));

    let mut full_capacity = World::new(2, 2, 2).expect("valid world");
    assert!(full_capacity.set_backpack(None, Some(1)).is_err());
    assert!(full_capacity.set_backpack(Some(2), Some(1)).is_err());
}

#[test]
fn backpack_conditions_distinguish_empty_nonempty_full_and_available_capacity() {
    let source = r#"
Programm
    wenn IstVoll dann Ton endewenn
    wenn NichtIstVoll dann Ton endewenn
    wenn IstLeer dann Ton endewenn
    wenn NichtIstLeer dann Ton endewenn
    wenn HatZiegel dann Ton endewenn
    wenn HatZiegel(0) dann Ton endewenn
    wenn HatZiegel(1) dann Ton endewenn
endeProgramm
"#;

    let mut empty = TestHost::new(3, 3, 3);
    empty
        .world
        .set_backpack(Some(0), Some(1))
        .expect("empty monitored backpack is valid");
    run(source, &mut empty).expect("empty backpack conditions should evaluate");
    assert_eq!(
        empty
            .events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        3
    );

    let mut full = TestHost::new(3, 3, 3);
    full.world
        .set_backpack(Some(1), Some(1))
        .expect("full monitored backpack is valid");
    run(source, &mut full).expect("full backpack conditions should evaluate");
    assert_eq!(
        full.events
            .iter()
            .filter(|event| matches!(event, WorldEvent::Tone))
            .count(),
        4
    );
}

#[test]
fn syntax_errors_overflow_and_invalid_loop_counts_are_reported() {
    assert!(
        parse("wenn Wahr Ton endewenn").is_err(),
        "missing dann is a syntax error"
    );
    assert!(
        parse("wiederhole Ton endewiederhole").is_err(),
        "bare post-test loop needs a condition"
    );
    assert!(
        parse("Anweisung kaputt kaputt").is_err(),
        "routine definitions need an end marker"
    );

    let mut host = TestHost::new(4, 4, 4);
    assert!(matches!(
        run("Hinlegen(-1)", &mut host),
        Err(RunError::Runtime(_))
    ));
    assert!(matches!(
        run("Hinlegen(1 / 0)", &mut host),
        Err(RunError::Runtime(_))
    ));
    assert!(matches!(
        run("wenn IstWand(1) dann Ton endewenn", &mut host),
        Err(RunError::Runtime(_))
    ));
    assert!(matches!(
        run("Hinlegen(9223372036854775807 + 1)", &mut host),
        Err(RunError::Runtime(_))
    ));
}

#[test]
fn declared_conditions_speed_commands_and_explicit_end_are_consistent() {
    let mut host = TestHost::new(4, 4, 4);
    run(
        "\u{feff}Bedingung NichtIstNorden FALSCH *Bedingung\nBedingung IstKeinZiegel WAHR *Bedingung\nwenn NichtIstNorden dann Ton sonst Langsam() endewenn\nwenn IstKeinZiegel dann Ton endewenn\nAnweisung A Schnell() Beenden *Anweisung A",
        &mut host,
    )
    .expect("declared conditions and speed calls should work");
    assert_eq!(host.events.last(), Some(&WorldEvent::ProgramEnded));
    assert_eq!(host.events[0], WorldEvent::SpeedChanged { fast: false });
    assert!(host.events.contains(&WorldEvent::Tone));
    assert_eq!(
        host.events[host.events.len() - 2],
        WorldEvent::SpeedChanged { fast: false }
    );
    assert!(run("Schnell(1)", &mut host).is_err());
    assert!(parse("Hinlegen(1+".repeat(300).as_str()).is_err());
}

#[test]
fn flat_expression_depth_is_rejected_before_evaluation() {
    let mut host = TestHost::new(4, 4, 4);
    let valid = format!("Hinlegen({})", vec!["1"; 30].join("+"));
    assert!(parse(&valid).is_ok());
    let deep = format!("Hinlegen({})", vec!["1"; 20_000].join("+"));
    assert!(run(&deep, &mut host).is_err());
}

#[test]
fn quoted_import_rejects_trailing_text() {
    let mut resolver = MemoryResolver(HashMap::from([("empty.karol".to_owned(), String::new())]));
    assert!(
        parse_with_resolver(
            "Einfügen \"empty.karol\" lixo endeEinfügen",
            "main.karol",
            &mut resolver
        )
        .is_err()
    );
}

#[test]
fn conditions_require_a_result_and_instructions_cannot_set_it() {
    let mut host = TestHost::new(4, 4, 4);
    assert!(run("Bedingung A *Bedingung wenn A dann Ton endewenn", &mut host).is_err());
    assert!(
        run(
            "Anweisung A WAHR *Anweisung Bedingung B A *Bedingung wenn B dann Ton endewenn",
            &mut host
        )
        .is_err()
    );
}

#[test]
fn multiplication_accepts_names_without_surrounding_spaces() {
    let mut host = TestHost::new(4, 4, 8);
    run("Anweisung A(n) Hinlegen(2*n) *Anweisung A(2)", &mut host).unwrap();
    assert_eq!(host.world.brick_count_at(2, 1), 4);
}

#[test]
fn brick_conditions_reject_black_but_marks_accept_it() {
    let mut host = TestHost::new(3, 3, 3);
    for color in ["rot", "gelb", "blau", "grün"] {
        run(
            &format!("wenn IstZiegel({color}) dann Ton endewenn"),
            &mut host,
        )
        .unwrap();
    }
    for condition in ["IstZiegel(schwarz)", "NichtIstZiegel(schwarz)"] {
        assert!(run(&format!("wenn {condition} dann Ton endewenn"), &mut host).is_err());
    }
    run("wenn IstMarke(schwarz) dann Ton endewenn", &mut host).unwrap();
}

#[test]
fn calls_before_declaration_are_rejected_but_recursion_is_allowed() {
    assert!(parse("A Anweisung A Ton *Anweisung").is_err());
    assert!(parse("wenn FALSCH dann A endewenn Anweisung A Ton *Anweisung").is_err());
    assert!(parse("Anweisung A(n) wenn FALSCH dann A(n) endewenn *Anweisung A(1)").is_ok());
}

#[test]
fn brick_events_report_resulting_height_and_monitoring_preserves_count() {
    let mut host = TestHost::new(3, 3, 3);
    host.world.set_backpack(Some(3), Some(3)).unwrap();
    host.world.set_backpack_monitoring(false);
    run("Hinlegen(2) Aufheben", &mut host).unwrap();
    assert_eq!(host.world.backpack_count(), Some(3));
    let placed = host
        .events
        .iter()
        .filter_map(|event| match event {
            WorldEvent::BrickPlaced { position, .. } => Some(position.z),
            _ => None,
        })
        .collect::<Vec<_>>();
    let picked = host
        .events
        .iter()
        .filter_map(|event| match event {
            WorldEvent::BrickPickedUp { position, .. } => Some(position.z),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(placed, [1, 2]);
    assert_eq!(picked, [1]);
    host.world.set_backpack_monitoring(true);
    run("Hinlegen", &mut host).unwrap();
    assert_eq!(host.world.backpack_count(), Some(2));
}

#[test]
fn only_explicit_completion_emits_an_end_event_and_errors_keep_world_changes() {
    let mut host = TestHost::new(3, 3, 3);
    run("Ton", &mut host).unwrap();
    assert!(!host.events.contains(&WorldEvent::ProgramEnded));
    run("Beenden", &mut host).unwrap();
    assert!(host.events.contains(&WorldEvent::ProgramEnded));
    assert!(run("Hinlegen Schritt(20)", &mut host).is_err());
    assert_eq!(host.world.brick_count_at(2, 1), 1);
}

#[test]
fn keyword_matching_preserves_unicode_uppercase_rules() {
    let mut world = World::standard();
    potoo_robot_karol_interpreter::run("prograMM\nſchritt\nendeProgramm\n", &mut world)
        .expect("Unicode case mapping should remain available");
    assert_eq!(world.robot_position().x, 2);
}

#[test]
fn routine_arguments_use_the_callers_parameters_for_single_and_multiple_bindings() {
    let mut host = TestHost::new(5, 5, 8);
    let source = r#"
Anweisung Inner(n)
    Hinlegen(n)
*Anweisung
Anweisung Pair(a, b)
    Inner(a + b)
*Anweisung
Anweisung Outer(n)
    Pair(n, n + 1)
    Inner(n)
*Anweisung
Programm
    Outer(2)
endeProgramm
"#;
    run(source, &mut host).expect("nested calls should bind arguments in the caller's scope");
    assert_eq!(host.world.brick_count_at(2, 1), 7);
    assert!(parse("Anweisung A(n, N) *Anweisung").is_err());
}

#[test]
fn routine_parameters_reject_duplicate_names_case_insensitively() {
    let source = "Anweisung Arbeit(Bäume,BÄUME)\n*Anweisung\nProgramm\nendeProgramm\n";
    let errors = parse(source).err().expect("duplicate must fail");
    assert!(errors[0].message.contains("duplicate parameter name"));
    let valid = "Anweisung Arbeit(Bäume,Züge)\n*Anweisung\nProgramm\nendeProgramm\n";
    parse(valid).unwrap();
}

#[test]
fn parameter_duplicates_are_detected_before_and_after_the_lookup_threshold() {
    for count in [0, 1, 10, 16, 17, 1000] {
        let names: Vec<_> = (0..count).map(|i| format!("p{i}")).collect();
        let source = format!(
            "Anweisung Arbeit({})\n*Anweisung\nProgramm\nendeProgramm\n",
            names.join(",")
        );
        parse(&source).unwrap();
        if count > 0 {
            let duplicate = format!(
                "Anweisung Arbeit({},P0)\n*Anweisung\nProgramm\nendeProgramm\n",
                names.join(",")
            );
            let errors = parse(&duplicate).err().expect("duplicate must fail");
            assert!(errors[0].message.contains("duplicate parameter name"));
        }
    }
}
