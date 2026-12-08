use dpo_optimize::manual_results::{self, Comparison, Observation};

fn result(mass: f64, seconds: u64) -> Observation {
    Observation {
        slicer_version: "test-1".into(),
        comparison_setup: "same orientation, preset and settings".into(),
        source_reference: "user screenshot reference".into(),
        total_filament_g: mass,
        support_filament_g: None,
        time_seconds: seconds,
        matches_plan_and_setup: true,
    }
}

#[test]
fn reported_deltas_preserve_tradeoffs_and_missing_support() {
    let base = result(100., 7200);
    let Comparison::Compared(delta) =
        manual_results::compare(&base, &result(80., 5400)).expect("valid")
    else {
        panic!("comparison");
    };
    assert_eq!(delta.total_filament_g, -20.);
    assert_eq!(delta.total_filament_percent, Some(-20.));
    assert_eq!(delta.time_seconds, -1800);
    assert_eq!(delta.time_percent, Some(-25.));
    assert_eq!(delta.support_filament_g, None);
    let Comparison::Compared(delta) =
        manual_results::compare(&base, &result(120., 3600)).expect("valid")
    else {
        panic!("comparison");
    };
    assert_eq!(delta.total_filament_percent, Some(20.));
    assert_eq!(delta.time_percent, Some(-50.));
}

#[test]
fn zero_and_missing_baselines_never_invent_percentages_or_support() {
    let mut base = result(0., 0);
    base.support_filament_g = Some(0.);
    let mut trial = result(1., 1);
    let Comparison::Compared(delta) = manual_results::compare(&base, &trial).expect("valid") else {
        panic!("comparison");
    };
    assert_eq!(delta.total_filament_percent, None);
    assert_eq!(delta.time_percent, None);
    assert_eq!(delta.support_filament_g, None);
    trial.support_filament_g = Some(1.);
    let Comparison::Compared(delta) = manual_results::compare(&base, &trial).expect("valid") else {
        panic!("comparison");
    };
    assert_eq!(delta.support_filament_g, Some(1.));
    assert_eq!(delta.support_filament_percent, None);
    base.total_filament_g = f64::MIN_POSITIVE;
    trial.total_filament_g = 1_000_000.;
    let Comparison::Compared(delta) = manual_results::compare(&base, &trial).expect("valid") else {
        panic!("comparison");
    };
    assert_eq!(delta.total_filament_percent, None);
}

#[test]
fn different_versions_or_setups_block_comparisons() {
    let base = result(10., 100);
    let mut trial = base.clone();
    trial.slicer_version = "other".into();
    assert!(matches!(
        manual_results::compare(&base, &trial),
        Ok(Comparison::DifferentSetup)
    ));
    trial.slicer_version = base.slicer_version.clone();
    trial.comparison_setup = "other".into();
    assert!(matches!(
        manual_results::compare(&base, &trial),
        Ok(Comparison::DifferentSetup)
    ));
}

#[test]
fn invalid_estimates_provenance_and_unconfirmed_results_are_rejected() {
    let base = result(10., 100);
    for value in [f64::NAN, f64::INFINITY, -1., 1_000_001.] {
        let mut invalid = base.clone();
        invalid.total_filament_g = value;
        assert!(invalid.validate().is_err());
    }
    for value in [f64::NAN, f64::INFINITY, -1., 11.] {
        let mut invalid = base.clone();
        invalid.support_filament_g = Some(value);
        assert!(invalid.validate().is_err());
    }
    for value in [
        "".into(),
        " untrimmed".into(),
        "line\nbreak".into(),
        "x".repeat(129),
    ] {
        let mut invalid = base.clone();
        invalid.slicer_version = value;
        assert!(invalid.validate().is_err());
    }
    let mut invalid = base.clone();
    invalid.matches_plan_and_setup = false;
    assert!(invalid.validate().is_err());
    invalid = base;
    invalid.time_seconds = 31_536_001;
    assert!(invalid.validate().is_err());
}
