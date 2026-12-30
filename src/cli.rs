#[path = "repair.rs"]
mod repair;
use signal_hook::{consts::SIGINT, flag};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{
    env,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};
use victor_core::Ollama;

struct Interrupt {
    idle: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}
impl Interrupt {
    fn install() -> io::Result<Self> {
        let idle = Arc::new(AtomicBool::new(true));
        let cancelled = Arc::new(AtomicBool::new(false));
        flag::register_conditional_shutdown(SIGINT, 130, idle.clone())?;
        flag::register(SIGINT, cancelled.clone())?;
        Ok(Self { idle, cancelled })
    }
    fn reply(
        &self,
        session: &mut victor_core::Session<'_>,
        prompt: &str,
        stream: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.cancelled.store(false, Ordering::SeqCst);
        let mut out = io::stdout().lock();
        let mut printed = false;
        self.idle.store(false, Ordering::SeqCst);
        let result = session.respond(
            prompt,
            stream,
            || self.cancelled.load(Ordering::SeqCst),
            |part| {
                if stream {
                    printed = true;
                    write!(out, "{}", clean(part))?;
                    out.flush()?;
                }
                Ok(())
            },
        );
        self.idle.store(true, Ordering::SeqCst);
        if printed {
            writeln!(out)?;
        }
        let answer = result?;
        if !stream {
            writeln!(out, "{}", clean(&answer))?;
        }
        Ok(())
    }
}
const HELP: &str = "VictorCLI by Victorious
Use victor or vl for any command.
  victor models list
  victor tasks [--history]
  victor diagnose < build.log
  victor fix [--file PATH ...] [--build] [--attempts 1..3] [--system SYSTEM] [--timeout SECONDS] [--run] [--record]
  victor build | test [--system cargo|gradle|python] [--run] [--timeout SECONDS] [--record]
  victor create [--apply] [--parents] FILE TASK
  victor create [--apply] [--parents] --stdin FILE
  victor edit [--apply] FILE TASK
  victor edit [--apply] --files FILE FILE ... -- TASK
  victor checkpoints
  victor undo [--apply] ID
  victor search TEXT
  victor status | diff [--staged]
  victor sessions | history NAME | resume NAME
  In chat use /save NAME to store a private local snapshot.
  victor [--model NAME] review [--staged | --last-commit] [--file PATH] [--preview | --yes] [TASK]
  victor [--model NAME] plan [--preview | --yes] [--file PATH] TASK
  victor [--model NAME] [chat | PROMPT]
  victor [--model NAME] --stdin PROMPT

Use --stream or --no-stream before the command. Ctrl-C cancels a reply.
Select a model with --model or VICTOR_MODEL. Set VICTOR_PORT for a custom
loopback port (default 11434). In chat use /model NAME, /clear or /exit.";
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}
fn project_task(
    words: &[String],
    model: Option<&str>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use victor_core::tasks;
    let fix = words[0] == "fix";
    let mut action = if fix { "test" } else { words[0].as_str() };
    let mut files = Vec::new();
    let mut attempts = 1u8;
    if action == "tasks" {
        if words.len() == 1 {
            let available = tasks::detect();
            if available.is_empty() {
                return Err("No supported tasks in this directory.".into());
            }
            for task in available {
                writeln!(
                    io::stdout(),
                    "{} {}  {}",
                    task.system,
                    task.action,
                    task.command()
                )?;
            }
        } else if words == ["tasks", "--history"] {
            for row in tasks::history()? {
                writeln!(io::stdout(), "{row}")?;
            }
        } else {
            return Err("Use tasks or tasks --history.".into());
        }
        return Ok(ExitCode::SUCCESS);
    }
    let (mut execute, mut log, mut seconds, mut system) = (false, false, 600u64, None);
    let mut args = words[1..].iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "--file" if fix => files.push(args.next().ok_or("Missing path")?.to_owned()),
            "--attempts" if fix => {
                attempts = args.next().ok_or("Missing attempt count")?.parse()?
            }
            "--build" if fix => action = "build",
            "--run" => execute = true,
            "--record" => log = true,
            "--timeout" => seconds = args.next().ok_or("Missing timeout")?.parse()?,
            "--system" if system.is_none() => system = Some(args.next().ok_or("Missing system")?),
            _ => return Err("Unexpected task option. Use victor --help.".into()),
        }
    }
    if !(1..=3600).contains(&seconds) {
        return Err("Timeout must be 1–3600 seconds.".into());
    }
    if log && !execute {
        return Err("--record requires --run.".into());
    }
    let mut candidates = tasks::detect()
        .into_iter()
        .filter(|t| t.action == action && system.is_none_or(|s| s == t.system));
    let task = candidates
        .next()
        .ok_or("No matching task. Check vl tasks in the project directory.")?;
    if candidates.next().is_some() {
        return Err("Multiple matching tasks. Choose --system cargo, gradle or python.".into());
    }
    let mut summary = format!(
        "Directory {:?}\nCommand {}\nTimeout {seconds}s",
        env::current_dir()?,
        task.command()
    );
    if fix {
        if !(1..=3).contains(&attempts) {
            return Err("Select 1 to 3 repair attempts.".into());
        }
        if !files.is_empty() {
            victor_core::edit::Change::prepare_repair(&files, "Check repair eligibility")?;
            summary.push_str(&format!("\nRepair targets {files:?}"));
        } else {
            summary.push_str("\nSelect repair target from reported source locations after failure");
        }
        summary.push_str(&format!(" · proposal limit {attempts}"));
    }
    if !execute {
        writeln!(
            io::stdout(),
            "{summary}\nPreview only. Add --run to request execution."
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("Execution requires a visible interactive terminal.".into());
    }
    eprintln!(
        "{summary}\nProject code runs as your user with filesystem, environment and network access."
    );
    eprint!("Type RUN to execute: ");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if answer.trim() != "RUN" {
        eprintln!("Cancelled. No task started.");
        return Ok(ExitCode::SUCCESS);
    }
    if fix {
        return repair::Repair {
            files,
            attempts,
            model,
            task,
            timeout: std::time::Duration::from_secs(seconds),
            record: log,
        }
        .run();
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    flag::register(SIGINT, cancelled.clone())?;
    flag::register(signal_hook::consts::SIGTERM, cancelled.clone())?;
    let code = tasks::execute(task, std::time::Duration::from_secs(seconds), log, || {
        cancelled.load(Ordering::SeqCst)
    })?;
    Ok(ExitCode::from(code))
}
fn creation(words: &[String], model: Option<&str>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use victor_core::edit::create::Creation;
    let undo = words[0] == "undo";
    let (mut apply, mut parents, mut stdin) = (false, false, false);
    let mut args = words[1..].iter().map(String::as_str).peekable();
    while let Some(&s) = args.peek() {
        match s {
            "--apply" => apply = true,
            "--parents" if !undo => parents = true,
            "--stdin" if !undo => stdin = true,
            "--" => {
                args.next();
                break;
            }
            flag if flag.starts_with('-') => return Err("Unknown creation option.".into()),
            _ => break,
        }
        args.next();
    }
    if apply && (!io::stderr().is_terminal() || (!stdin && !io::stdin().is_terminal())) {
        return Err("A visible terminal is required for confirmation.".into());
    }
    let name = args.next().ok_or("Missing filename or checkpoint ID.")?;
    let item = if undo {
        if args.next().is_some() {
            return Err("Use undo [--apply] ID.".into());
        }
        Creation::undo(name)?
    } else {
        let mut item = Creation::prepare(name, parents)?;
        if stdin {
            if args.next().is_some() {
                return Err("Supply input with --stdin or a generation task, not both.".into());
            }
            let mut body = String::new();
            io::stdin().take(60001).read_to_string(&mut body)?;
            item.set_text(body)?;
        } else {
            let task = args.collect::<Vec<_>>().join(" ");
            if task.trim().is_empty() || task.len() > 4096 {
                return Err("Supply a creation task of 1–4096 bytes.".into());
            }
            let client = Ollama::new(
                env::var("VICTOR_PORT")
                    .unwrap_or_else(|_| "11434".into())
                    .parse()?,
            );
            let prompt = format!(
                "Create a new source file. Return only a JSON object with one string field named content containing the complete plain file text. No Markdown fences or path fields.\nFile: {name:?}\nTask: {task}"
            );
            item.propose(&client.session(model)?.ask(&prompt)?)?;
        }
        item
    };
    if !apply {
        write!(io::stdout(), "{}", item.preview())?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut tty = if stdin {
        Some(io::BufReader::new(std::fs::File::open("/dev/tty")?))
    } else {
        None
    };
    let mut err = io::stderr().lock();
    write!(err, "{}Type APPLY to confirm: ", item.preview())?;
    err.flush()?;
    let mut response = String::new();
    if let Some(reader) = tty.as_mut() {
        io::BufRead::read_line(reader, &mut response)?;
    } else {
        io::stdin().read_line(&mut response)?;
    }
    if response.trim() != "APPLY" {
        writeln!(err, "Cancelled.")?;
    } else if undo {
        item.remove()?;
        writeln!(err, "Removed file. Parent directories retained.")?;
    } else {
        let id = item.apply()?;
        writeln!(err, "Created. Undo with vl undo --apply {id}")?;
    }
    Ok(ExitCode::SUCCESS)
}
fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1).peekable();
    let mut model = env::var("VICTOR_MODEL").ok();
    let mut stream = None;
    let mut literal = false;
    let mut pipe = false;
    while let Some(arg) = args.peek() {
        match arg.as_str() {
            "-h" | "--help" => {
                writeln!(io::stdout(), "{HELP}")?;
                return Ok(ExitCode::SUCCESS);
            }
            "--version" => {
                writeln!(io::stdout(), "victor {}", env!("CARGO_PKG_VERSION"))?;
                return Ok(ExitCode::SUCCESS);
            }
            "--model" => {
                args.next();
                model = Some(args.next().ok_or("Missing model name")?)
            }
            "--stream" | "--no-stream" => stream = Some(args.next().unwrap() == "--stream"),
            "--stdin" => {
                pipe = true;
                args.next();
            }
            "--" => {
                literal = true;
                args.next();
                break;
            }
            s if s.starts_with('-') => return Err("Unknown option. Use victor --help.".into()),
            _ => break,
        }
    }
    let words: Vec<_> = args.collect();
    if !literal
        && !pipe
        && (words.first().is_some_and(|s| s == "create")
            || (words.first().is_some_and(|s| s == "undo")
                && words.last().is_some_and(|s| s.starts_with('c'))))
    {
        return creation(&words, model.as_deref());
    }
    if !literal && !pipe && words == ["diagnose"] {
        if io::stdin().is_terminal() {
            return Err("Pipe a log to vl diagnose.".into());
        }
        let mut bytes = Vec::new();
        io::stdin().take(1048577).read_to_end(&mut bytes)?;
        if bytes.len() > 1048576 {
            return Err("Log exceeds 1 MiB. Pipe a smaller excerpt.".into());
        }
        let locations = victor_core::diagnostics::locate(&String::from_utf8_lossy(&bytes))?;
        if locations.is_empty() {
            return Err("No eligible source location found.".into());
        }
        for loc in locations {
            writeln!(io::stdout(), "{}:{}", loc.path, loc.line)?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    if !literal
        && !pipe
        && matches!(
            words.first().map(String::as_str),
            Some("tasks" | "build" | "test" | "fix")
        )
    {
        return project_task(&words, model.as_deref());
    }
    use victor_core::sessions::{self, Saved};
    let mut saved = None;
    if !literal && !pipe {
        let result = match words.first().map(String::as_str) {
            Some("checkpoints") if words.len() == 1 => Some(
                victor_core::edit::checkpoints()?
                    .into_iter()
                    .map(|n| format!("{n}\n"))
                    .collect(),
            ),
            Some("search") => Some(victor_core::plan::search(&words[1..].join(" "))?),
            Some("status" | "diff") => Some(victor_core::review::local(&words)?),
            Some("sessions") if words.len() == 1 => Some(
                sessions::list()?
                    .into_iter()
                    .map(|n| format!("{n}\n"))
                    .collect(),
            ),
            Some("history") if words.len() == 2 => Some(Saved::load(&words[1])?.transcript()),
            Some("resume") if words.len() == 2 => {
                if !io::stdin().is_terminal() {
                    return Err("Resume requires an interactive terminal.".into());
                }
                saved = Some(Saved::load(&words[1])?);
                None
            }
            Some("sessions" | "resume" | "history") => {
                return Err("Use sessions, resume NAME or history NAME.".into());
            }
            _ => None,
        };
        if let Some(output) = result {
            write!(io::stdout(), "{}", clean(&output))?;
            return Ok(ExitCode::SUCCESS);
        }
    }
    let client = Ollama::new(
        env::var("VICTOR_PORT")
            .unwrap_or_else(|_| "11434".into())
            .parse()?,
    );
    if !literal && !pipe && matches!(words.first().map(String::as_str), Some("edit" | "undo")) {
        use victor_core::edit::Change;
        let apply = words.get(1).is_some_and(|s| s == "--apply");
        let args = &words[1 + usize::from(apply)..];
        if apply && !io::stdin().is_terminal() {
            return Err("Applying changes requires a terminal.".into());
        }
        let mut changes = match (words[0].as_str(), args) {
            ("edit", [flag, rest @ ..]) if flag == "--files" => {
                let split = rest
                    .iter()
                    .position(|s| s == "--")
                    .ok_or("Use --files A B -- TASK")?;
                let paths = &rest[..split];
                let task = rest[split + 1..].join(" ");
                if !(2..=8).contains(&paths.len()) {
                    return Err("Select 2 to 8 files.".into());
                }
                let mut seen = std::collections::HashSet::new();
                let mut pending = Vec::new();
                for path in paths {
                    if !seen.insert(std::path::Path::new(path)) {
                        return Err("Duplicate edit path.".into());
                    }
                    pending.push(Change::prepare(path, &task)?);
                }
                let mut session = client.session(model.as_deref())?;
                let mut proposals = Vec::new();
                for (mut change, prompt) in pending {
                    session.clear();
                    let answer = session.ask(&prompt)?;
                    change
                        .propose(&answer)
                        .map_err(|e| format!("{:?}: {e}", change.path()))?;
                    proposals.push(change);
                }
                proposals
            }
            ("edit", [path, task @ ..]) if !task.is_empty() => {
                let (mut change, prompt) = Change::prepare(path, &task.join(" "))?;
                let answer = client.session(model.as_deref())?.ask(&prompt)?;
                change.propose(&answer)?;
                vec![change]
            }
            ("undo", [id]) => Change::undo_group(id)?,
            _ => return Err("Use edit [--apply] FILE TASK or undo [--apply] ID.".into()),
        };
        if !apply {
            for change in changes {
                write!(io::stdout(), "{}", change.preview())?;
            }
            return Ok(ExitCode::SUCCESS);
        }
        let mut err = io::stderr().lock();
        if !err.is_terminal() {
            return Err("Review requires a visible terminal on stderr.".into());
        }
        if changes.len() > 1 && words[0] == "edit" {
            let mut selected = Vec::new();
            for change in changes {
                write!(err, "{}Include this file? [y/N/q] ", change.preview())?;
                err.flush()?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                match line.trim() {
                    "y" | "Y" | "yes" => selected.push(change),
                    "n" | "N" | "no" | "" => {}
                    _ => {
                        writeln!(err, "Cancelled. No files written.")?;
                        return Ok(ExitCode::SUCCESS);
                    }
                }
            }
            if selected.is_empty() {
                writeln!(err, "No files selected.")?;
                return Ok(ExitCode::SUCCESS);
            }
            changes = selected;
        }
        for c in &changes {
            write!(err, "{}", c.preview())?;
        }
        write!(err, "Type APPLY to write {} file(s): ", changes.len())?;
        err.flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if answer.trim() == "APPLY" {
            let id = Change::apply_group(&changes)?;
            writeln!(err, "Applied. Undo with vl undo --apply {id}")?;
        } else {
            writeln!(err, "Cancelled. No changes written.")?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    if !literal && !pipe && words == ["models", "list"] {
        let models = client.models()?;
        if models.is_empty() {
            return Err("No eligible local models installed.".into());
        }
        for m in models {
            writeln!(io::stdout(), "{}", clean(&m))?
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut prompt = words.join(" ");
    let command = words.first().map(String::as_str);
    if !literal && !pipe && matches!(command, Some("plan" | "review")) {
        use victor_core::review::{self, Source};
        let review = command == Some("review");
        let mut source = None;
        let mut preview = false;
        let mut yes = false;
        let mut focus = None;
        let mut args = words[1..].iter().map(String::as_str).peekable();
        while let Some(&arg) = args.peek() {
            match arg {
                "--preview" => preview = true,
                "--staged" | "--last-commit" if review => {
                    if source.is_some() {
                        return Err("Choose one Git snapshot".into());
                    }
                    source = Some(if arg == "--staged" {
                        Source::Staged
                    } else {
                        Source::LastCommit
                    });
                }
                "--yes" => yes = true,
                "--file" => {
                    args.next();
                    focus = Some(args.next().ok_or("Missing file path")?);
                    continue;
                }
                "--" => {
                    args.next();
                    break;
                }
                a if a.starts_with('-') => return Err("Unknown context option".into()),
                _ => break,
            }
            args.next();
        }
        if preview && yes {
            return Err("Choose --preview or --yes".into());
        }
        let task = args.collect::<Vec<_>>().join(" ");
        let plan = if review {
            review::build(source.unwrap_or(Source::Staged), focus, &task)?
        } else {
            victor_core::plan::build(&task, focus)?
        };
        eprintln!(
            "Selected context ({} prompt bytes)\n{}",
            plan.prompt.len(),
            clean(&plan.preview)
        );
        if preview {
            writeln!(io::stdout(), "{}", clean(&plan.prompt))?;
            return Ok(ExitCode::SUCCESS);
        }
        if !yes {
            if !io::stdin().is_terminal() {
                return Err(
                    "Review with --preview first. Use --yes to send without confirmation.".into(),
                );
            }
            eprint!("Send this context to local Ollama? [y/N] ");
            io::stderr().flush()?;
            let mut response = String::new();
            io::stdin().read_line(&mut response)?;
            if !matches!(response.trim(), "y" | "Y" | "yes") {
                return Ok(ExitCode::SUCCESS);
            }
        }
        prompt = plan.prompt;
    }
    if pipe {
        if prompt.trim().is_empty() {
            return Err("--stdin requires a prompt".into());
        }
        prompt.push_str("\n\n");
        io::stdin().take(65537).read_to_string(&mut prompt)?;
        if prompt.len() > 65536 {
            return Err("Combined input exceeds 65536 bytes".into());
        }
    } else if (words.is_empty() || words == ["chat"]) && !io::stdin().is_terminal() {
        return Err("Interactive chat needs a terminal. Use --stdin PROMPT for piped text.".into());
    }
    let resume = saved.is_some();
    let mut session = if let Some(snapshot) = saved {
        snapshot.resume(&client)?
    } else {
        client.session(model.as_deref())?
    };
    let interrupt = Interrupt::install()?;
    if pipe || (!resume && !words.is_empty() && words != ["chat"]) {
        return interrupt
            .reply(
                &mut session,
                &prompt,
                stream.unwrap_or_else(|| io::stdout().is_terminal()),
            )
            .map(|_| ExitCode::SUCCESS);
    }
    eprintln!("VictorCLI · {} · /clear · /exit", clean(session.model()));
    loop {
        eprint!("victor> ");
        io::stderr().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        match line.trim() {
            "/exit" | "/quit" => break,
            "/clear" => session.clear(),
            "/save" => eprintln!("Use /save NAME"),
            s if s.starts_with("/save ") => match session.save(s[6..].trim()) {
                Ok(()) => eprintln!("Saved local snapshot"),
                Err(e) => eprintln!("{}", clean(&e.to_string())),
            },
            "/model" => eprintln!("{}", clean(session.model())),
            s if s.starts_with("/model ") => match client.session(Some(s[7..].trim())) {
                Ok(next) => {
                    session = next;
                    eprintln!("New session · {}", clean(session.model()))
                }
                Err(e) => eprintln!("{}", clean(&e.to_string())),
            },
            "" => continue,
            s => {
                if let Err(e) = interrupt.reply(&mut session, s, stream.unwrap_or(true)) {
                    eprintln!("{}", clean(&e.to_string()));
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
pub fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|err| err.kind() == io::ErrorKind::BrokenPipe) =>
        {
            ExitCode::from(141)
        }
        Err(e) => {
            eprintln!("victor: {}", clean(&e.to_string()));
            if e.downcast_ref::<io::Error>()
                .is_some_and(|err| err.kind() == io::ErrorKind::Interrupted)
            {
                ExitCode::from(130)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
