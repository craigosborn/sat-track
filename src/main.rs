#![cfg(all(feature = "cli", feature = "web"))]

use chrono::{DateTime, Utc};
use clap::{arg, command, Command};
use sat_track::{transform, Observer, Satellite};
use std::io::Write;
use std::thread::sleep;
use std::time::{Duration, Instant};
use tracing::warn;

const LIVE_UPDATE_INTERVAL: f64 = 0.016;

fn cli() -> Command {
    command!()
        .allow_negative_numbers(true)
        .arg(
            arg!(-i --id <CATNR> "Target's NORAD Catalog Number (1-9 digits)")
                .value_parser(clap::value_parser!(u64)),
        )
        .arg(
            arg!(-x --lon <LONGITUDE> "Observer's longitude in degrees")
                .value_parser(clap::value_parser!(f64)),
        )
        .arg(
            arg!(-y --lat <LATITUDE> "Observer's latitude in degrees")
                .value_parser(clap::value_parser!(f64)),
        )
        .arg(
            arg!(-z --elev <ELEVATION> "Observer's elevation in meters MSL")
                .value_parser(clap::value_parser!(f64)),
        )
        .arg(
            arg!(-t --time <TIME> "Time of observation YYYY-MM-DDTHH-mm-SS.sss+HH:mm")
                .value_parser(clap::value_parser!(String)),
        )
        .arg(arg!(-l --live "Show live tracking updates"))
}

fn main() {
    let args = cli().get_matches();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Observer
    let mut observer = match (args.get_one("lat"), args.get_one("lon")) {
        (Some(lat), Some(lon)) => Observer::from_lat_lon(*lat, *lon),
        _ => Observer::from_ip().unwrap_or_default(),
    };
    if let Some(elev) = args.get_one("elev") {
        observer.elev = *elev;
    }
    if let Some(time) = args.get_one::<String>("time").as_ref() {
        match DateTime::parse_from_rfc3339(time) {
            Ok(t) => observer.time = t,
            Err(e) => warn!("Failed to parse time: {e}"),
        }
    }

    // Target
    let id = args.get_one("id").cloned().unwrap_or(25544);
    let sat = Satellite::from_norad_cat(id).unwrap();

    // Output
    if args.get_flag("live") {
        println!(
            "Tracking {} press Ctrl+C to stop",
            sat.elements.object_name.clone().unwrap_or_default().trim()
        );
        loop {
            let t0 = Instant::now();
            observer.time = Utc::now().into();
            print!("\r{}", calc_look_angle(&observer, &sat));
            let _ = std::io::stdout().flush();
            let wait = LIVE_UPDATE_INTERVAL - t0.elapsed().as_secs_f64();
            if wait > 0.0 {
                sleep(Duration::from_secs_f64(wait))
            }
        }
    } else {
        println!("{sat:?}");
        println!("{observer:?}");
        println!("{}", calc_look_angle(&observer, &sat));
    }
}

pub fn calc_look_angle(observer: &Observer, sat: &Satellite) -> String {
    let geo_prediction = sat.predict(&observer.time);
    let position = geo_prediction.position;
    let look = transform::tally(
        observer.position(),
        (position.0, position.1, position.2 * 1e3),
    );
    format!(
        "Look {{ azimuth: {:.9?} deg, elevation: {:.9} deg, range: {:.6} km }}",
        look.0,
        look.1,
        look.2 / 1e3
    )
}
