//! Quadruped leg gait simulation + input tuning (`dpo-leg`) as Tauri commands.
//!
//! `leg_sim_start` runs the optimizer on its own thread and returns a job id;
//! the UI polls `leg_sim_poll` for progress (refreshed about every 80 ms) and the
//! final result, and `leg_sim_stop` ends the run early. A stopped run still
//! returns the best inputs found so far.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dpo_leg::{Assessment, Request, Run, RunProgress, RunResult};
use serde::Serialize;
use tauri::State;

/// Finished jobs kept for a late poll; older ones are dropped.
const MAX_JOBS: usize = 8;
const PROGRESS_EVERY: Duration = Duration::from_millis(80);

#[derive(Default)]
struct Job {
    stop: AtomicBool,
    snap: Mutex<Snapshot>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub progress: Option<RunProgress>,
    pub result: Option<RunResult>,
    pub error: Option<String>,
    pub done: bool,
}

#[derive(Default)]
pub struct LegSimState {
    next: AtomicU64,
    jobs: Mutex<HashMap<u64, Arc<Job>>>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn publish(job: &Job, update: impl FnOnce(&mut Snapshot)) {
    if let Ok(mut s) = job.snap.lock() {
        update(&mut s);
    }
}

fn work(job: &Job, request: Request) {
    let mut run = match Run::new(request) {
        Ok(run) => run,
        Err(e) => {
            publish(job, |s| {
                s.error = Some(e);
                s.done = true;
            });
            return;
        }
    };
    let mut last = Instant::now();
    let mut stopped = false;
    loop {
        if job.stop.load(Ordering::Relaxed) {
            stopped = true;
            break;
        }
        let finished = run.step();
        if finished {
            break;
        }
        if last.elapsed() >= PROGRESS_EVERY {
            let p = run.progress();
            publish(job, |s| s.progress = Some(p));
            last = Instant::now();
        }
    }
    let result = run.result(stopped);
    publish(job, |s| {
        s.progress = Some(result.progress.clone());
        s.result = Some(result);
        s.done = true;
    });
}

/// Starts a tuning run; returns its id.
#[tauri::command]
pub fn leg_sim_start(state: State<'_, LegSimState>, request: Request) -> Result<u64, String> {
    let id = state.next.fetch_add(1, Ordering::Relaxed) + 1;
    let job = Arc::new(Job::default());
    {
        let mut jobs = state.jobs.lock().map_err(err)?;
        // Stop anything still running (one run at a time) and trim old results.
        for j in jobs.values() {
            j.stop.store(true, Ordering::Relaxed);
        }
        while jobs.len() >= MAX_JOBS {
            let Some(&oldest) = jobs.keys().min() else {
                break;
            };
            jobs.remove(&oldest);
        }
        jobs.insert(id, job.clone());
    }
    std::thread::Builder::new()
        .name(format!("leg-sim-{id}"))
        .spawn(move || work(&job, request))
        .map_err(err)?;
    Ok(id)
}

/// Latest progress, and the result once the run ends.
#[tauri::command]
pub fn leg_sim_poll(state: State<'_, LegSimState>, id: u64) -> Result<Snapshot, String> {
    let job = state
        .jobs
        .lock()
        .map_err(err)?
        .get(&id)
        .cloned()
        .ok_or("unknown simulation run")?;
    let snap = job.snap.lock().map_err(err)?.clone();
    Ok(snap)
}

/// Asks a run to stop; it finishes the current step and reports its best inputs.
#[tauri::command]
pub fn leg_sim_stop(state: State<'_, LegSimState>, id: u64) -> Result<(), String> {
    if let Some(job) = state.jobs.lock().map_err(err)?.get(&id) {
        job.stop.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Simulates the inputs as they are (no tuning): gait, balance, rough terrain.
#[tauri::command]
pub async fn leg_sim_evaluate(request: Request) -> Result<Assessment, String> {
    tauri::async_runtime::spawn_blocking(move || dpo_leg::opt::evaluate(&request))
        .await
        .map_err(err)
}
