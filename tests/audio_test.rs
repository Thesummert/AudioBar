#[cfg(test)]
mod audio_test {

    use std::{
        thread,
        time::{Duration, Instant},
    };

    use flexaudio::Error;

    #[test]
    fn test_sample() -> Result<(), String> {
        // 测试声音采集
        let mut audio = match AudioBar::audio_sample::AudioSample::AudioSample::new() {
            Ok(audio) => audio,
            Err(e) => {
                println!("Open failed {}", e);
                return Err("Failed test sample open".to_string());
            }
        };
        match audio.start() {
            Ok(_) => println!("Open success"),
            Err(e) => {
                println!("Open failed {}", e);
                return Err("Failed test sample open".to_string());
            }
        }
        // 尝试采集8192轮
        let mut datas = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);

        while Instant::now() < deadline && datas.len() < 8192 {
            if let Some(sample) = audio.get_fresh_data() {
                datas.push(sample);
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        }

        if datas.len() > 0 {
            println!("Success test sample");
        } else {
            println!("No record");
        }
        audio.stop().unwrap();
        Ok(())
    }
}
