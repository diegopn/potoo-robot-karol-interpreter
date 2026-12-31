use potoo_robot_karol_interpreter::{Direction, Host, World, WorldEvent, run};

struct QuietHost(World);

impl Host for QuietHost {
    fn world(&self) -> &World {
        &self.0
    }

    fn world_mut(&mut self) -> &mut World {
        &mut self.0
    }

    fn on_event(&mut self, _: WorldEvent) {}
}

#[test]
fn nested_conditions_restore_the_outer_result() {
    let source = "Bedingung Inner WAHR *Bedingung\n\
                  Bedingung Outer FALSCH wenn Inner dann WAHR endewenn *Bedingung\n\
                  Programm wenn Outer dann LinksDrehen endewenn endeProgramm";
    let mut host = QuietHost(World::standard());
    run(source, &mut host).unwrap();
    assert_eq!(host.0.direction(), Direction::North);
}

#[test]
fn instructions_cannot_set_an_outer_condition_result() {
    let source = "Anweisung Invalid WAHR *Anweisung\n\
                  Bedingung Outer Invalid *Bedingung\n\
                  Programm wenn Outer dann Schnell endewenn endeProgramm";
    assert!(run(source, &mut QuietHost(World::standard())).is_err());
}
