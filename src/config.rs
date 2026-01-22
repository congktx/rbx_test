use dotenvy::dotenv;
use once_cell::sync::Lazy;

#[derive(Clone)]
pub struct Config {
    pub path_folder_log: String,
    pub day_continuous_need: u32,
    pub page_unique_need: usize,
}

pub static CONFIG: Lazy<Config> = Lazy::new(|| {
    dotenv().ok();

    Config {
        path_folder_log: String::from("./logs"),
        day_continuous_need: 3,
        page_unique_need: 2
    }
});
