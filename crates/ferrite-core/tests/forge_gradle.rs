//! Checks the preserved Forge engine through the native Ferrite JobHandle adapter.
use ferrite_core::{buildtool,launcher,project::BuildSystem,runner::{self,RunEvent}};
use std::{path::PathBuf,sync::{Arc,mpsc},time::{Duration,Instant}};

fn task(root:&std::path::Path,command:&str) -> (runner::JobHandle,mpsc::Receiver<RunEvent>) {
    let step=buildtool::task_step(root,BuildSystem::Gradle,command).unwrap();
    let (tx,rx)=mpsc::channel(); (runner::spawn(vec![step],tx,Arc::new(||{})),rx)
}
fn collect(rx:mpsc::Receiver<RunEvent>) -> (bool,String,usize) {
    let mut text=String::new(); let mut problems=0;
    loop { match rx.recv_timeout(Duration::from_secs(180)).expect("Gradle timeout") {
        RunEvent::Stdout(s)|RunEvent::Stderr(s)=>text.push_str(&s),
        RunEvent::Info(s)=>{text.push_str(&s);text.push('\n');},
        RunEvent::JavaProblem(_)=>problems+=1,
        RunEvent::Finished(ok)=>return(ok,text,problems),_=>{}
    } }
}
#[test]
#[ignore="requires FORGE_TEST_EXISTING_PROJECT; rebuilds the project and starts/stops its Minecraft client"]
fn furry_rebuild_and_client_through_native_runner() {
    let root=PathBuf::from(std::env::var_os("FORGE_TEST_EXISTING_PROJECT").unwrap());
    runner::set_options(runner::BuildOptions { jdk_home:Some(PathBuf::from(launcher::detect_java("corretto-25"))),..Default::default() });
    let (_,rx)=task(&root,"tasks --all --offline"); let (ok,out,_)=collect(rx); assert!(ok,"{out}");
    let tasks=launcher::parse_tasks(&out); assert!(tasks.iter().any(|t|t.name=="runClient"),"{out}"); assert!(tasks.iter().any(|t|t.name=="runServer")); println!("{} tasks imported",tasks.len());
    let (_,rx)=task(&root,"clean build --offline"); let (ok,out,_)=collect(rx); println!("{out}"); assert!(ok,"{out}");
    let (job,rx)=task(&root,"runClient --offline"); let deadline=Instant::now()+Duration::from_secs(120); let mut initialized=false; let mut out=String::new();
    while Instant::now()<deadline { match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(RunEvent::Stdout(s))|Ok(RunEvent::Stderr(s))=>{out.push_str(&s);if out.contains("OpenAL initialized")||out.contains("Sound engine started")||out.contains("Created: "){initialized=true;break;}},
        Ok(RunEvent::Finished(_))=>break,_=>{}
    } }
    job.stop(); let (ok,tail,_)=collect(rx); out.push_str(&tail); println!("{out}"); assert!(initialized,"Client did not initialize"); assert!(!ok); assert!(!job.is_running());
}
#[test]
#[ignore="requires FORGE_TEST_PROJECT; writes Main.java in a dedicated scratch project"]
fn quoted_arguments_and_java_diagnostics_through_native_runner() {
    let root=PathBuf::from(std::env::var_os("FORGE_TEST_PROJECT").unwrap());
    runner::set_options(runner::BuildOptions::default());
    let file=root.join("src/main/java/Main.java"); std::fs::write(&file,"public class Main { int x = \"wrong\"; }\n").unwrap();
    let (_,rx)=task(&root,"compileJava --offline"); let (ok,out,count)=collect(rx); assert!(!ok); assert!(count>0,"{out}");
    std::fs::write(&file,"public class Main { int x = 42; }\n").unwrap();
    let (_,rx)=task(&root,"compileJava forgeEcho --offline \"-PforgeMessage=hello world\""); let (ok,out,count)=collect(rx); assert!(ok,"{out}"); assert_eq!(count,0); assert!(out.contains("FORGE_ECHO=hello world"),"{out}");
}
