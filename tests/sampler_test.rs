#[cfg(test)]
mod sampler_test {
    use std::{
        fs::{self, File},
        io::{BufWriter, Write},
        thread,
        time::Duration,
    };

    use AudioBar::sampler::sampler::{AudioChannelNum::AudioSingleChannel, SamplerThread};
    use ringbuf::traits::Consumer;

    #[test]
    fn sampler_test() -> Result<(), String> {
        let mut audio = match AudioBar::audio_sample::AudioSample::AudioSample::new() {
            Ok(audio) => audio,
            Err(e) => return Err(format!("Failed to open audio sample: {e}")),
        };

        audio.start()?;
        let mut sampler = SamplerThread::new(AudioSingleChannel, 1024, audio.take_consumer());
        sampler.start().expect("failed to open sampler thread");

        // 采集并处理 1 秒音频。
        thread::sleep(Duration::from_secs(1));

        sampler.stop().expect("failed to stop sampler thread");
        audio.stop()?;

        let mut consumer = sampler
            .take_consumer()
            .ok_or_else(|| "Failed to take FFT result consumer".to_string())?;

        let output_dir = std::path::Path::new("target");
        fs::create_dir_all(output_dir).map_err(|e| e.to_string())?;
        let file = File::create(output_dir.join("sampler_fft.csv"))
            .map_err(|e| e.to_string())?;
        let mut writer = BufWriter::new(file);
        writeln!(writer, "frame,channel,bin,magnitude").map_err(|e| e.to_string())?;

        let mut frame_index = 0;
        while let Some(channels) = consumer.try_pop() {
            for (channel_index, spectrum) in channels.iter().enumerate() {
                for (bin_index, magnitude) in spectrum.iter().enumerate() {
                    writeln!(
                        writer,
                        "{frame_index},{channel_index},{bin_index},{magnitude}"
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            frame_index += 1;
        }

        if frame_index == 0 {
            println!("No FFT results were produced");
        }

        writer.flush().map_err(|e| e.to_string())?;
        println!("Exported {frame_index} FFT frames to target/sampler_fft.csv");
        Ok(())
    }
}
