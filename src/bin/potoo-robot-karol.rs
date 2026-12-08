use std::{
    env, fs,
    io::{self, Write},
    process, thread,
    time::Duration,
};

use potoo_robot_karol_interpreter::{
    Color, Direction, FilesystemResolver, Host, RunError, World, WorldError, WorldEvent,
    run_with_resolver,
};

#[derive(Default)]
struct Configuration {
    width: Option<u32>,
    length: Option<u32>,
    height: Option<u32>,
    robot: Option<(u32, u32, Direction)>,
    maximum_jump: Option<u32>,
    backpack: Option<u64>,
    capacity: Option<Option<u64>>,
    backpack_monitoring: bool,
    setup: Vec<WorldSetup>,
}

enum WorldSetup {
    Bricks(u32, u32, Vec<Color>),
    Mark(u32, u32, Color),
    Cuboid(u32, u32),
    Wall(u32, u32, Direction),
}

struct ConsoleHost {
    world: World,
}

impl Host for ConsoleHost {
    fn world(&self) -> &World {
        &self.world
    }

    fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    fn on_event(&mut self, event: WorldEvent) {
        match event {
            WorldEvent::Waited { milliseconds } => {
                thread::sleep(Duration::from_millis(milliseconds));
            }
            WorldEvent::Tone => {
                print!("\x07");
                let _ = io::stdout().flush();
            }
            _ => {}
        }
    }
}

fn main() {
    if let Err(message) = run_cli() {
        eprintln!("{message}");
        process::exit(1);
    }
}

fn run_cli() -> Result<(), String> {
    let mut arguments = env::args_os();
    let executable = arguments
        .next()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let Some(source_path) = arguments.next() else {
        return Err(usage(&executable));
    };
    if source_path == "--help" || source_path == "-h" {
        println!("{}", usage(&executable));
        return Ok(());
    }
    let mut configuration = Configuration {
        backpack_monitoring: true,
        ..Configuration::default()
    };
    let options = arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let mut index = 0;
    while index < options.len() {
        let option = options[index].as_str();
        let value = |offset: usize| -> Result<&str, String> {
            options
                .get(index + offset)
                .map(String::as_str)
                .ok_or_else(|| usage(&executable))
        };
        match option {
            "--help" | "-h" => {
                println!("{}", usage(&executable));
                return Ok(());
            }
            "--size" => {
                configuration.width = Some(parse_u32(value(1)?, "world width")?);
                configuration.length = Some(parse_u32(value(2)?, "world length")?);
                index += 3;
            }
            "--height" => {
                configuration.height = Some(parse_u32(value(1)?, "world height")?);
                index += 2;
            }
            "--robot" => {
                configuration.robot = Some((
                    parse_u32(value(1)?, "robot x coordinate")?,
                    parse_u32(value(2)?, "robot y coordinate")?,
                    parse_direction(value(3)?)?,
                ));
                index += 4;
            }
            "--jump" => {
                configuration.maximum_jump = Some(parse_u32(value(1)?, "maximum jump height")?);
                index += 2;
            }
            "--backpack" => {
                configuration.backpack = Some(parse_u64(value(1)?, "backpack count")?);
                index += 2;
            }
            "--capacity" => {
                configuration.capacity = Some(if value(1)? == "unlimited" {
                    None
                } else {
                    Some(parse_u64(value(1)?, "backpack capacity")?)
                });
                index += 2;
            }
            "--no-backpack-monitor" => {
                configuration.backpack_monitoring = false;
                index += 1;
            }
            "--bricks" => {
                let x = parse_u32(value(1)?, "brick x coordinate")?;
                let y = parse_u32(value(2)?, "brick y coordinate")?;
                let colors = value(3)?
                    .split(',')
                    .map(|name| {
                        Color::from_name(name)
                            .filter(|color| *color != Color::Black)
                            .ok_or_else(|| format!("unknown brick color `{name}`"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                configuration.setup.push(WorldSetup::Bricks(x, y, colors));
                index += 4;
            }
            "--mark" => {
                configuration.setup.push(WorldSetup::Mark(
                    parse_u32(value(1)?, "mark x coordinate")?,
                    parse_u32(value(2)?, "mark y coordinate")?,
                    Color::from_name(value(3)?).ok_or_else(|| {
                        format!("unknown mark color `{}`", value(3).unwrap_or(""))
                    })?,
                ));
                index += 4;
            }
            "--cuboid" => {
                configuration.setup.push(WorldSetup::Cuboid(
                    parse_u32(value(1)?, "cuboid x coordinate")?,
                    parse_u32(value(2)?, "cuboid y coordinate")?,
                ));
                index += 3;
            }
            "--wall" => {
                configuration.setup.push(WorldSetup::Wall(
                    parse_u32(value(1)?, "wall x coordinate")?,
                    parse_u32(value(2)?, "wall y coordinate")?,
                    parse_direction(value(3)?)?,
                ));
                index += 4;
            }
            _ => return Err(usage(&executable)),
        }
    }

    let source = fs::read_to_string(&source_path)
        .map_err(|error| format!("{}: {error}", source_path.to_string_lossy()))?;
    let source_identifier = fs::canonicalize(&source_path)
        .unwrap_or_else(|_| source_path.clone().into())
        .to_string_lossy()
        .into_owned();
    let width = configuration.width.unwrap_or(10);
    let length = configuration.length.unwrap_or(10);
    let height = configuration.height.unwrap_or(10);
    let mut host = ConsoleHost {
        world: World::new(width, length, height).map_err(world_error)?,
    };
    if let Some(maximum_jump) = configuration.maximum_jump {
        host.world.set_maximum_jump_height(maximum_jump);
    }
    for setting in configuration.setup {
        match setting {
            WorldSetup::Bricks(x, y, colors) => {
                host.world.set_bricks(x, y, colors).map_err(world_error)?;
            }
            WorldSetup::Mark(x, y, color) => {
                host.world
                    .set_mark(x, y, Some(color))
                    .map_err(world_error)?;
            }
            WorldSetup::Cuboid(x, y) => {
                host.world.set_cuboid(x, y, true).map_err(world_error)?;
            }
            WorldSetup::Wall(x, y, direction) => {
                host.world.add_wall(x, y, direction).map_err(world_error)?;
            }
        }
    }
    let capacity = configuration.capacity.unwrap_or(None);
    let backpack = configuration.backpack.or_else(|| capacity.map(|_| 0));
    host.world
        .set_backpack(backpack, capacity)
        .map_err(world_error)?;
    host.world
        .set_backpack_monitoring(configuration.backpack_monitoring);
    if let Some((x, y, direction)) = configuration.robot {
        host.world.set_robot(x, y, direction).map_err(world_error)?;
    }

    let mut resolver = FilesystemResolver;
    run_with_resolver(&source, &source_identifier, &mut resolver, &mut host).map_err(run_error)?;
    print_world(&host.world).map_err(|error| error.to_string())?;
    Ok(())
}

fn print_world(world: &World) -> io::Result<()> {
    let stdout = io::stdout();
    let mut output = io::BufWriter::new(stdout.lock());
    let position = world.robot_position();
    writeln!(
        output,
        "Robot Karol: ({}, {}, {}) facing {}",
        position.x,
        position.y,
        position.z,
        direction_name(world.direction())
    )?;
    if !world.backpack_monitoring() {
        writeln!(output, "Backpack monitoring: disabled")?;
    } else {
        match (world.backpack_count(), world.backpack_capacity()) {
            (None, _) => writeln!(output, "Backpack: unlimited bricks")?,
            (Some(count), Some(capacity)) => {
                writeln!(output, "Backpack: {count}/{capacity} bricks")?;
            }
            (Some(count), None) => writeln!(output, "Backpack: {count} bricks")?,
        }
    }
    for (x, y, colors) in world.brick_stacks_iter() {
        write!(output, "Bricks at ({x}, {y}): ")?;
        for (index, color) in colors.iter().enumerate() {
            if index > 0 {
                output.write_all(b", ")?;
            }
            write!(output, "{}", color.name())?;
        }
        writeln!(output)?;
    }
    for (x, y, color) in world.marks_iter() {
        writeln!(output, "Mark at ({x}, {y}): {}", color.name())?;
    }
    for (x, y) in world.cuboids_iter() {
        writeln!(output, "Cuboid at ({x}, {y})")?;
    }
    output.flush()
}

fn parse_u32(value: &str, description: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|_| format!("invalid {description}: `{value}`"))
}

fn parse_u64(value: &str, description: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .map_err(|_| format!("invalid {description}: `{value}`"))
}

fn parse_direction(value: &str) -> Result<Direction, String> {
    Direction::from_name(value)
        .ok_or_else(|| format!("unknown direction `{value}`; use north, east, south, or west"))
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
    }
}

fn world_error(error: WorldError) -> String {
    error.message
}

fn run_error(error: RunError) -> String {
    error.to_string()
}

fn usage(executable: &str) -> String {
    format!(
        "Usage: {executable} <program.karol> [--size WIDTH LENGTH] [--height N] [--robot X Y DIRECTION] [--jump N] [--backpack N] [--capacity N|unlimited] [--bricks X Y COLOR[,COLOR...]] [--mark X Y COLOR] [--cuboid X Y] [--wall X Y DIRECTION] [--no-backpack-monitor]"
    )
}
