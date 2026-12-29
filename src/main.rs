use std::{
    env,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};
use victor_core::Ollama;
const HELP: &str = "VictorCLI by Victorious
  victor models list
  victor [--model NAME] plan [--preview | --yes] [--file PATH] TASK
  victor [--model NAME] [chat | PROMPT]
  victor [--model NAME] --stdin PROMPT

Select a model with --model or VICTOR_MODEL. Set VICTOR_PORT for a custom
loopback port (default 11434). In chat use /model NAME, /clear or /exit.";
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1).peekable();
    let mut model = env::var("VICTOR_MODEL").ok();
    let mut literal = false;
    let mut pipe = false;
    while let Some(arg) = args.peek() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--version" => {
                println!("victor {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--model" => {
                args.next();
                model = Some(args.next().ok_or("Missing model name")?)
            }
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
    let client = Ollama::new(
        env::var("VICTOR_PORT")
            .unwrap_or_else(|_| "11434".into())
            .parse()?,
    );
    if !literal && !pipe && words == ["models", "list"] {
        let models = client.models()?;
        if models.is_empty() {
            return Err("No eligible local models installed.".into());
        }
        for m in models {
            println!("{}", clean(&m))
        }
        return Ok(());
    }
    let mut prompt = words.join(" ");
    if !literal && !pipe && words.first().is_some_and(|s| s == "plan") {
        let mut preview = false;
        let mut yes = false;
        let mut focus = None;
        let mut args = words[1..].iter().map(String::as_str).peekable();
        while let Some(&arg) = args.peek() {
            match arg {
                "--preview" => preview = true,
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
                a if a.starts_with('-') => return Err("Unknown plan option".into()),
                _ => break,
            }
            args.next();
        }
        if preview && yes {
            return Err("Choose --preview or --yes".into());
        }
        let plan = victor_core::plan::build(&args.collect::<Vec<_>>().join(" "), focus)?;
        eprintln!(
            "Selected context ({} prompt bytes)\n{}",
            plan.prompt.len(),
            clean(&plan.preview)
        );
        if preview {
            println!("{}", clean(&plan.prompt));
            return Ok(());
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
                return Ok(());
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
    let mut session = client.session(model.as_deref())?;
    if pipe || (!words.is_empty() && words != ["chat"]) {
        println!("{}", clean(&session.ask(&prompt)?));
        return Ok(());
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
            "/model" => eprintln!("{}", clean(session.model())),
            s if s.starts_with("/model ") => match client.session(Some(s[7..].trim())) {
                Ok(next) => {
                    session = next;
                    eprintln!("New session · {}", clean(session.model()))
                }
                Err(e) => eprintln!("{}", clean(&e.to_string())),
            },
            "" => continue,
            s => match session.ask(s) {
                Ok(a) => println!("{}", clean(&a)),
                Err(e) => eprintln!("{}", clean(&e.to_string())),
            },
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("victor: {}", clean(&e.to_string()));
            ExitCode::FAILURE
        }
    }
}
