use std::error::Error;
use std::fs::File;
use std::io::BufWriter;

use egui::Rect;
use serde::Serialize;

use crate::fractal_app::structs_and_enums::{SegmentTransformation, Fractal, PointVectorSegment};

// Save current params to a json file,
// in preparation for benchmarking.
pub fn save_bench_prep_parallel_struct_to_json(
    rect: Rect,
    initiator: &PointVectorSegment,
    fractal: &Fractal,
    transformations: &Vec<SegmentTransformation>,
    max_depth: usize,
) -> Result<(), Box<dyn Error>> {
    #[derive(Debug, Serialize)]
    pub struct BenchParallelPaintFractalLinesRef<'a> {
        pub rect: Rect,
        pub initiator: &'a PointVectorSegment,
        pub fractal: &'a Fractal,
        pub transformations: &'a Vec<SegmentTransformation>,
        pub max_depth: usize,
    }

    let bench = BenchParallelPaintFractalLinesRef {
        rect,
        initiator,
        fractal,
        transformations,
        max_depth,
    };

    let file = File::create("bench_prep_parallel_struct.json")?;
    let writer = BufWriter::new(file);
    serde_json::to_writer_pretty(writer, &bench)?;
    Ok(())
}
