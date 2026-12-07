pub mod sampler {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering::SeqCst},
        },
        thread::{self, JoinHandle},
        time::Duration,
        vec,
    };

    use ringbuf::{
        HeapCons, HeapProd, HeapRb,
        traits::{Producer, Split},
    };

    use crate::audio_sample::AudioSample::get_fresh_data;
    use crate::{
        dsp::FftChannel, sampler::sampler::AudioChannelNum::AudioSingleChannel,
        sliding_buffer::SlidingBuffer,
    };

    #[derive(PartialEq)]
    pub enum AudioChannelNum {
        AudioSingleChannel, // 单通道模式
        AudioDualChannel,   // 双通道模式
    }

    const SLIDING_SIZE: u32 = 512; // 滑动窗口

    struct Sampler {
        channel_num: AudioChannelNum, // 通道数量设置 单通道模式将两通道合并传入fft
        fft: Option<Vec<FftChannel>>, // FFT 实例 允许创建多个
        audio_consumer: Option<HeapCons<[f32; 2]>>, // 音频的所有权
        scratch: Vec<[f32; 2]>,       // 存储临时数据
        input_buffer: Vec<Vec<f32>>,  // 输入缓冲区
        audio_buffer: SlidingBuffer::SlidingBuffer<[f32; 2]>, // 存储音频数据
        sliding_time: u32,            // 滑动次数
    }

    pub struct SampleOutput {
        spectrum: Vec<Vec<f32>>,
    }

    pub struct SamplerThread {
        sampler: Option<Sampler>,
        thread: Option<JoinHandle<(Sampler, Arc<AtomicBool>, HeapProd<Vec<Vec<f32>>>)>>, // dsp处理线程
        is_running: Arc<AtomicBool>,
        producer: Option<HeapProd<Vec<Vec<f32>>>>,
        consumer: Option<HeapCons<Vec<Vec<f32>>>>,
    }

    impl SamplerThread {
        pub fn new(
            channel: AudioChannelNum,
            size: usize,
            audio: Option<HeapCons<[f32; 2]>>,
        ) -> Self {
            log::info!("正在初始化采样线程");
            let fft = match channel {
                AudioChannelNum::AudioSingleChannel => Some(vec![FftChannel::new(size)]),
                AudioChannelNum::AudioDualChannel => {
                    Some(vec![FftChannel::new(size), FftChannel::new(size)])
                }
            };

            let scratch = vec![[0.0f32; 2]; size];

            let audio_buffer = SlidingBuffer::SlidingBuffer::<[f32; 2]>::new(size);

            let input_buffer = match channel {
                AudioSingleChannel => vec![vec![0.0f32; size]],
                AudioChannelNum::AudioDualChannel => vec![vec![0.0f32; size]; 2],
            };

            // 初始化多线程通信
            // 1 秒音频通常会产生数十个 FFT 帧，留出足够空间供调用方稍后读取。
            let rb = HeapRb::<Vec<Vec<f32>>>::new(256);
            let (producer, consumer) = rb.split();

            let sampler = Sampler {
                channel_num: channel,
                fft: fft,
                audio_consumer: audio,
                scratch: scratch,
                audio_buffer: audio_buffer,
                sliding_time: 0,
                input_buffer,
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
                run_sampler(sampler, running, producer)
            }));

            Ok(())
        }

        pub fn stop(&mut self) -> Result<(), String> {
            log::info!("Stop sampler thread");
            self.is_running.store(false, SeqCst);
            if let Some(thread) = self.thread.take() {
                let (sampler, running, producer) = match thread.join() {
                    Ok((sampler, running, producer)) => (sampler, running, producer),
                    Err(e) => {
                        log::error!("Failed to stop sampler thread");
                        return Err("Failed to stop sampler thread".to_string());
                    }
                };

                // 取回所有权
                self.sampler = Some(sampler);
                self.is_running = running;
                self.producer = Some(producer);
            }

            Ok(())
        }

        // 获取消费者所有权
        pub fn take_consumer(&mut self) -> Option<HeapCons<Vec<Vec<f32>>>> {
            self.consumer.take()
        }
    }

    // 采样线程函数
    fn run_sampler(
        mut sampler: Sampler,
        running: Arc<AtomicBool>,
        mut producer: HeapProd<Vec<Vec<f32>>>,
    ) -> (Sampler, Arc<AtomicBool>, HeapProd<Vec<Vec<f32>>>) {
        while running.load(SeqCst) {
            let data = get_fresh_data(&mut sampler.audio_consumer);
            match data {
                Some(dat) => {
                    if sampler.audio_buffer.is_full() {
                        sampler.sliding_time += 1;
                    }
                    sampler.audio_buffer.push([dat[0], dat[1]]);
                }
                // 没有数据的时候 将线程延迟1ms
                None => thread::sleep(Duration::from_millis(1)),
            };
            // 当序列满足要求的时候 进行fft
            if sampler.audio_buffer.is_full() && sampler.sliding_time > SLIDING_SIZE {
                match sampler.audio_buffer.copy_buffer(&mut sampler.scratch) {
                    Ok(_) => match sampler.channel_num {
                        // 单通道模式 合并两个声道输入
                        AudioSingleChannel => {
                            for i in 0..sampler.scratch.len() {
                                sampler.input_buffer[0][i] =
                                    (sampler.scratch[i][0] + sampler.scratch[i][1]) * 0.5f32;
                            }
                        }
                        // 双通道 单独存储
                        AudioChannelNum::AudioDualChannel => {
                            for i in 0..sampler.scratch.len() {
                                sampler.input_buffer[0][i] = sampler.scratch[i][0];
                                sampler.input_buffer[1][i] = sampler.scratch[i][1];
                            }
                        }
                    },
                    Err(e) => {
                        log::error!("sliding error: {}", e);
                    }
                }
                sampler.sliding_time = 0;

                // 处理fft
                match sampler.channel_num {
                    AudioSingleChannel => match &mut sampler.fft {
                        Some(fft) => {
                            if fft[0].process(&sampler.input_buffer[0]).is_ok() {
                                let dat = vec![fft[0].get_result().clone()];
                                if !producer.try_push(dat).is_ok() {
                                    log::error!("Failed to write producer in samppler thread");
                                }
                            } else {
                                log::error!("Failed to process fft in samppler thread");
                            };
                        }
                        None => {
                            log::error!("None fft instance found in sampler thread");
                        }
                    },
                    AudioChannelNum::AudioDualChannel => match &mut sampler.fft {
                        Some(fft) => {
                            if fft[0].process(&sampler.input_buffer[0]).is_ok()
                                && fft[1].process(&sampler.input_buffer[1]).is_ok()
                            {
                                let dat =
                                    vec![fft[0].get_result().clone(), fft[1].get_result().clone()];
                                if !producer.try_push(dat).is_ok() {
                                    log::error!("Failed to write producer in samppler thread");
                                }
                            } else {
                                log::error!("Failed to process fft in samppler thread");
                            };
                        }
                        None => {
                            log::error!("None fft instance found in sampler thread");
                        }
                    },
                }
            }
        }

        log::info!("Sampler thread exit");

        // 归还所有权
        (sampler, running, producer)
    }
}
