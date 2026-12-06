pub mod AudioSample {

    use core::str;
    use std::{
        sync::{
            Arc,
            atomic::{
                AtomicBool,
                Ordering::{AcqRel, SeqCst},
            },
        },
        thread::{self, JoinHandle, Thread},
        time::Duration,
    };

    use flexaudio::{Error, SourceKind, Stream, open, stream};
    use ringbuf::{
        HeapCons, HeapProd, HeapRb, consumer, producer,
        traits::{Consumer, Producer, Split},
    };

    pub struct AudioSample {
        // 音频流
        stream: Option<Stream>,
        // 多线程
        thread: Option<JoinHandle<(Stream, HeapProd<[f32; 2]>)>>,
        is_running: Arc<AtomicBool>,
        producer: Option<HeapProd<[f32; 2]>>,
        consumer: Option<HeapCons<[f32; 2]>>,
    }

    impl AudioSample {
        // 新建实例
        pub fn new() -> Result<Self, Error> {
            // 启动stream
            let stream = match open(flexaudio::StreamConfig {
                kind: SourceKind::SystemLoopback,
                ..Default::default()
            }) {
                Ok(stream) => stream,
                Err(e) => {
                    log::error!("Failed to open a stream {}", e.to_string());
                    return Err(e);
                }
            };

            // 初始化缓冲区
            let rb = HeapRb::<[f32; 2]>::new(8192);
            let (producer, consumer) = rb.split();

            Ok(AudioSample {
                stream: Some(stream),
                thread: None,
                is_running: Arc::new(AtomicBool::new(false)),
                producer: Some(producer),
                consumer: Some(consumer),
            })
        }

        // 启动采集与线程
        pub fn start(&mut self) -> Result<(), String> {
            if self.thread.is_some() {
                log::error!("Faild to open new sample thread");
                return Err("Faild to open new sample thread".to_string());
            }

            // 更改所有权
            let mut stream = self.stream.take().ok_or({
                log::error!("Failed to get stream");
                "Failed to get stream"
            })?;
            let mut producer = self.producer.take().ok_or({
                log::error!("Failed to get producer");
                "Failed to get producer"
            })?;

            match stream.start() {
                Ok(stream) => stream,
                Err(e) => {
                    log::error!("Failed to start stream {}", e);
                    return Err("Failed to start stream".to_string());
                }
            };
            // 存储线程标志位
            self.is_running.store(true, SeqCst);
            let running = self.is_running.clone();
            self.thread = Some(thread::spawn(move || {
                while running.load(SeqCst) {
                    if let Some(chunk) = stream.poll_chunk() {
                        // 存储数据
                        for frame in chunk.data.chunks_exact(2) {
                            let data = [frame[0], frame[1]];
                            if producer.try_push(data).is_err() {
                                {
                                    log::error!("Failed to write buffer")
                                };
                            }
                        }
                    } else {
                        thread::sleep(Duration::from_millis(1));
                    }
                }

                (stream, producer)
            }));

            return Ok(());
        }

        pub fn stop(&mut self) -> Result<(), String> {
            // 关闭采集
            log::info!("Stop audio capture");
            self.is_running.store(false, SeqCst);
            if let Some(thread) = self.thread.take() {
                let (stream, producer) = match thread.join() {
                    Ok((stream, consumer)) => (stream, consumer),
                    Err(e) => {
                        log::error!("Failed to stop sample thread: {:?}", e);
                        return Err("Failed to stop sample thread".to_string());
                    }
                };

                // 取回所有权
                self.stream = Some(stream);
                self.producer = Some(producer);
            }

            Ok(())
        }

        pub fn get_fresh_data(&mut self) -> Option<[f32; 2]> {
            // 获取数据
            get_fresh_data(&mut self.consumer)
        }

        // 转交consumer所有权
        pub fn take_consumer(&mut self) -> Option<HeapCons<[f32; 2]>> {
            self.consumer.take()
        }
    }

    pub fn get_fresh_data(audio: &mut Option<HeapCons<[f32; 2]>>) -> Option<[f32; 2]> {
        // 获取数据
        if let Some(tmp) = audio.as_mut().and_then(|c| c.try_pop()) {
            if tmp.len() >= 2 {
                let data = [tmp[0], tmp[1]];
                return Some(data);
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
}
