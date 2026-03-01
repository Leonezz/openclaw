use anyhow::Result;
use ndarray::{Array1, Array2, Array3};
use ort::session::Session;
use ort::value::TensorRef;
use std::path::Path;

const WINDOW_SIZE: usize = 512; // 32ms at 16kHz
const SAMPLE_RATE: i64 = 16000;

pub struct VoiceActivityDetector {
    session: Session,
    // Silero VAD v5 uses a single state tensor instead of separate h/c
    state: Array3<f32>,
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
            state: Array3::zeros((2, 1, 128)),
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

            let input_tensor = TensorRef::from_array_view(&input)?;
            let sr_tensor = TensorRef::from_array_view(&sr)?;
            let state_tensor = TensorRef::from_array_view(&self.state)?;

            let outputs = self.session.run(ort::inputs![
                "input" => input_tensor,
                "state" => state_tensor,
                "sr" => sr_tensor,
            ])?;

            let (_shape, prob_data) = outputs["output"].try_extract_tensor::<f32>()?;
            let speech_prob = prob_data[0];

            // Update state from model output
            let (_shape, state_data) = outputs["stateN"].try_extract_tensor::<f32>()?;
            self.state = Array3::from_shape_vec((2, 1, 128), state_data.to_vec())?;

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
        self.state.fill(0.0);
        self.triggered = false;
        self.buffer.clear();
    }
}
