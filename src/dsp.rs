use std::{f32::consts::PI, sync::Arc, thread::JoinHandle};

use ringbuf::HeapProd;
use rustfft::{Fft, FftPlanner, num_complex::Complex};

pub struct FftChannel {
    // fft
    fft: Arc<dyn Fft<f32>>,
    fft_size: usize,

    // 频谱
    spectrum: Vec<f32>,
    // 窗
    window: Vec<f32>,
    window_len: usize,

    buffer: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
}

impl FftChannel {
    pub fn new(fft_size: usize) -> Self {
        // 新建fft实例
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(fft_size);

        // 周期型Hann窗
        let window: Vec<f32> = (0..fft_size)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / fft_size as f32).cos())
            .collect();

        Self {
            scratch: vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()],
            fft: fft,
            fft_size: fft_size,
            spectrum: vec![0.0; fft_size],
            buffer: vec![Complex::new(0.0, 0.0); fft_size],
            window_len: window.len(),
            window: window,
        }
    }

    pub fn process(&mut self, samples: &Vec<f32>) -> Result<(), String> {
        // 输入大小必须满足要求
        if samples.len() != self.fft_size {
            log::error!("Input size != fft size");
            return Err("Input size != fft size".to_string());
        }

        // 加窗
        for i in 0..samples.len() {
            self.buffer[i] = Complex::new(self.window[i] * samples[i], 0.0f32);
        }

        // fft
        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);

        // 归一化
        for i in 0..self.fft_size {
            let scale = if i == 0 || (self.fft_size % 2 == 0 && i == self.fft_size / 2) {
                1.0f32
            } else {
                2.0f32
            };
            self.spectrum[i] = self.buffer[i].norm() * scale / (self.window_len as f32);
        }

        Ok(())
    }

    // 获取结果
    pub fn get_result(&self) -> &Vec<f32> {
        &self.spectrum
    }
}
