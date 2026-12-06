use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    }, thread::{self, JoinHandle}, time::Duration, vec,
};

use ringbuf::{HeapCons, HeapProd, HeapRb, traits::Split};

use crate::{
    audio_sample::AudioSample::{AudioSample, get_fresh_data}, dsp::FftChannel, sampler::AudioChannelNum::AudioSingleChannel,
};

#[derive(PartialEq)]
pub enum AudioChannelNum {
    AudioSingleChannel, // 单通道模式
    AudioDualChannel,   // 双通道模式
}

struct Sampler {
    channel_num: AudioChannelNum, // 通道数量设置 单通道模式将两通道合并传入fft
    fft: Option<Vec<FftChannel>>, // FFT 实例 允许创建多个
    audio_consumer: Option<HeapCons<[f32; 2]>>, // 音频的所有权
    scratch: Vec<Vec<f32>> // 存储临时数据
}

pub struct SampleOutput {
    spectrum: Vec<Vec<f32>>,
}

pub struct SamplerThread {
    sampler: Option<Sampler>,
    thread: Option<JoinHandle<(Sampler)>>, // dsp处理线程
    is_running: Arc<AtomicBool>,
    producer: Option<HeapProd<Vec<f32>>>,
    consumer: Option<HeapCons<Vec<f32>>>,
}

impl SamplerThread {
    pub fn new(channel: AudioChannelNum, size: usize, audio: Option<HeapCons<[f32; 2]>>) -> Self {
        log::info!("正在初始化采样线程");
        let fft = match channel {
            AudioChannelNum::AudioSingleChannel => Some(vec![FftChannel::new(size)]),
            AudioChannelNum::AudioDualChannel => {
                Some(vec![FftChannel::new(size), FftChannel::new(size)])
            }
        };
        let scratch = match channel {
            AudioSingleChannel => vec![vec![0.0f32;size]],
            AudioChannelNum::AudioDualChannel => vec![vec![0.0f32;size]; 2],
        } ;

        // 初始化多线程通信
        let rb = HeapRb::<Vec<f32>>::new(if channel == AudioSingleChannel { 1 } else { 2 });
        let (producer, consumer) = rb.split();

        let sampler = Sampler {
            channel_num: channel,
            fft: fft,
            audio_consumer: audio,
            scratch:scratch,
        };

        log::info!("采样线程初始化成功");
        Self {
            sampler: Some(sampler),
            thread: None,
            is_running: Arc::new(AtomicBool::new(false)),
            producer: Some(producer),
            consumer: Some(consumer),
        }
    }

    // 启动dsp处理线程
    pub fn start(&mut self) -> Result<(), String> {
        if self.thread.is_some() {
            log::error!("Sampler thread is already running");
            return Err("Sampler thread is already running".to_string());
        }

        // 更改所有权
        let mut sampler = self.sampler.take().ok_or({
            log::error!("Failed to get sampler thread");
            "Failed to get sampler thread".to_string()
        })?;
        let mut producer = self.producer.take().ok_or({
            log::error!("Failed to get sampler thread producer");
            "Failed to get sampler thread producer".to_string()
        })?;
        self.is_running.store(true, SeqCst);
        let running = self.is_running.clone();

        self.thread = Some(thread::spawn(move || {
            // dsp线程 采样数据然后处理数据 处理完成后发送
            while running.load(SeqCst) {
                let data = get_fresh_data(&mut sampler.audio_consumer);
                let freq = match data {
                    Some(dat) => {
                        match sampler.channel_num {
                            AudioSingleChannel => {
                                let scracth = &mut sampler.scratch[0];
                                for i in 0..dat.len()  {
                                    scracth[i] = (dat[0] + dat[1]) * 0.5f32;
                                }
                            },
                            AudioChannelNum::AudioDualChannel => {
                                let (left, right ) = sampler.scratch.split_at_mut(1);
                            },
                        }
                    },
                    // 没有数据的时候 将线程延迟1ms
                    None => thread::sleep(Duration::from_millis(1)),
                };
            }

            log::info!("Sampler thread exit");

            (sampler)
        }));

        Ok(())
    }
}
