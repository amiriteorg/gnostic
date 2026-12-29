//! Where the program itself puts every part of the assembly, for comparison with other programs. Metres, board frame.
use gnostic_experiments::stage::Stage;
use gnostic_store::Fixtures;
use serde_json::json;
use std::path::Path;

pub fn write(f: &Fixtures, out: &Path) -> Result<(), String> {
    let s = Stage::read(f)?;
    let name = |id: u32| s.entity(id);
    // The cell's own parts are listed with the array.
    let parts: Vec<_> = s
        .model
        .solids
        .iter()
        .filter_map(|p| Some((p, name(p.id)?)))
        .filter(|(_, e)| e.kind != "cell")
        .map(|(p, e)| {
            json!({ "id": p.id, "name": e.name, "kind": e.kind, "net": e.net, "shape": format!("{:?}", p.kind),
                "centre": p.centre, "half": p.half, "turn": p.turn, "volume": p.volume() })
        })
        .collect();
    let [rows, columns] = s.array.die.count;
    let cells = [[0, 0], [0, columns - 1], [rows - 1, 0], [rows - 1, columns - 1], [512, 4096], [511, 4095]];
    let of_cell = |at: [u32; 2]| -> serde_json::Map<String, serde_json::Value> {
        let own = s.model.entities.iter().enumerate().filter(|(_, e)| e.kind == "cell");
        own.filter_map(|(k, e)| Some((e.name.clone(), json!(s.array.part(k as u32 + 1, at)?)))).collect()
    };
    let all = json!({
        "schema": 1, "frame": "board, metres, z = 0 on the upper copper",
        "solids": parts,
        "array": { "count": [rows, columns], "pitch": s.array.die.pitch, "silicon": s.array.silicon },
        "cells": cells.map(|c| json!({ "row_and_column": c, "parts": of_cell(c) })),
        "marks_in_the_drawing": s.array.die.marks, "bumps_in_the_drawing": s.array.die.bumps,
        "ids": s.model.entities.iter().enumerate().map(|(k, e)| json!([k + 1, e.name])).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())? + "\n";
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))
}
