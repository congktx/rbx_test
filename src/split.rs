use crate::config;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

const MAX_SIZE: u64 = 5 * 1024 * 1024; 

pub fn is_log_file(path: &Path) -> bool {
    path.is_file() && path.extension().map(|e| e == "log").unwrap_or(false)
}

pub fn part_path(original: &Path, idx: u32) -> PathBuf {
    let parent = original.parent().expect("log file must have parent dir");
    let split_dir = parent.join("split");
    std::fs::create_dir_all(&split_dir).expect("cannot create split directory");
    let stem = original.file_stem().unwrap().to_string_lossy();
    let file_name = format!("{}.{}.log", stem, format!("{:04}", idx));
    split_dir.join(file_name)
}


pub fn split_log(path: &Path) -> io::Result<()> {
    let reader = BufReader::new(File::open(path)?);

    let mut part_idx = 1;
    let mut current_size: u64 = 0;
    let mut writer = BufWriter::new(File::create(part_path(path, part_idx))?);

    for line in reader.lines() {
        let line = line? + "\n";
        let bytes = line.as_bytes();

        if current_size + bytes.len() as u64 > MAX_SIZE {
            writer.flush()?;
            part_idx += 1;
            writer = BufWriter::new(File::create(part_path(path, part_idx))?);
            current_size = 0;
        }

        writer.write_all(bytes)?;
        current_size += bytes.len() as u64;
    }

    writer.flush()?;
    Ok(())
}

pub fn run_split_log() -> io::Result<()> {
    dotenvy::dotenv().ok();

    let folder = PathBuf::from(config::CONFIG.path_folder_log.clone());

    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if is_log_file(&path) {
            println!("Splitting {:?}", path);
            split_log(&path)?;
        }
    }
    Ok(())
}
