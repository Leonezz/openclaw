use anyhow::Result;
use ndarray::{Array1, Array2, Array3};
use ort::session::Session;
use ort::value::TensorRef;
use std::path::Path;

const WINDOW_SIZE: usize = 512; // 32ms at 16kHz
const SAMPLE_RATE: i64 = 16000;

pub struct VoiceActivityDetector {
    session: Session,
    // Hidden state tensors (Silero VAD is stateful)
    h: Array3<f32>,
    c: Array3<f32>,
    threshold: f32,
    triggered: bool,
    // Buffer for accumulating samples until we have a full window
    buffer: Vec<f32>,
}

impl VoiceActivityDetector {
    pub fn new(model_path: &Path, threshold: f32) -> Result<Self> {
        let session = Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(model_path)?;

        Ok(Self {
            session,
            h: Array3::zeros((2, 1, 64)),
            c: Array3::zeros((2, 1, 64)),
            threshold,
            triggered: false,
            buffer: Vec::with_capacity(WINDOW_SIZE),
        })
    }

    /// Process audio samples and return VAD state transitions.
    /// Returns a vec of booleans: true = speech started, false = speech ended.
    /// Empty vec means no state change.
    pub fn process(&mut self, samples: &[f32]) -> Result<Vec<bool>> {
        let mut transitions = Vec::new();
        self.buffer.extend_from_slice(samples);

        while self.buffer.len() >= WINDOW_SIZE {
            let window: Vec<f32> = self.buffer.drain(..WINDOW_SIZE).collect();
            let input = Array2::from_shape_vec((1, WINDOW_SIZE), window)?;
            let sr = Array1::from_vec(vec![SAMPLE_RATE]);

            // ort 2.0: convert ndarray arrays to TensorRef for borrowed input
            let input_tensor = TensorRef::from_array_view(&input)?;
            let sr_tensor = TensorRef::from_array_view(&sr)?;
            let h_tensor = TensorRef::from_array_view(&self.h)?;
            let c_tensor = TensorRef::from_array_view(&self.c)?;

            let outputs = self.session.run(ort::inputs![
                "input" => input_tensor,
                "sr" => sr_tensor,
                "h" => h_tensor,
                "c" => c_tensor,
            ])?;

            // try_extract_tensor returns (&Shape, &[T]) in ort 2.0
            let (_shape, prob_data) = outputs["output"].try_extract_tensor::<f32>()?;
            let speech_prob = prob_data[0];

            // Update hidden states — extract flat slices and reshape into Array3
            let (_shape, hn_data) = outputs["hn"].try_extract_tensor::<f32>()?;
            self.h = Array3::from_shape_vec((2, 1, 64), hn_data.to_vec())?;

            let (_shape, cn_data) = outputs["cn"].try_extract_tensor::<f32>()?;
            self.c = Array3::from_shape_vec((2, 1, 64), cn_data.to_vec())?;

            let is_speech = speech_prob >= self.threshold;
            if is_speech != self.triggered {
                self.triggered = is_speech;
                transitions.push(is_speech);
            }
        }

        Ok(transitions)
    }

    pub fn is_speaking(&self) -> bool {
        self.triggered
    }

    pub fn reset(&mut self) {
        self.h.fill(0.0);
        self.c.fill(0.0);
        self.triggered = false;
        self.buffer.clear();
    }
}
