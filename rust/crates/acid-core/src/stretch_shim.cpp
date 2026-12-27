// Mono C ABI over the vendored Signalsmith Stretch header.
//
// Offline only: `stretch.rs` calls this from the UI thread to prepare whole-buffer renditions.
// Nothing on the audio path may call into this translation unit.

#include "signalsmith-stretch.h"

#include <cmath>
#include <cstddef>
#include <limits>

using SignalsmithStretch = signalsmith::stretch::SignalsmithStretch<float>;

extern "C" {

void* acid_stretch_create(float sample_rate) {
	if (!(sample_rate > 0.0f) || !std::isfinite(sample_rate)) return nullptr;
	auto* stretch = new SignalsmithStretch();
	stretch->presetDefault(1, sample_rate);
	stretch->setTransposeFactor(1, 0);
	return stretch;
}

void acid_stretch_destroy(void* handle) {
	delete static_cast<SignalsmithStretch*>(handle);
}

// `exact()` refuses input shorter than its seek length; callers pad up to at least this many
// samples. The margin covers the rounding error of deriving `playbackRate` from integer lengths.
size_t acid_stretch_min_input(void* handle, double playback_rate) {
	auto* stretch = static_cast<SignalsmithStretch*>(handle);
	if (!stretch || !(playback_rate > 0.0) || !std::isfinite(playback_rate)) return 0;
	double needed = static_cast<double>(stretch->inputLatency())
		+ playback_rate * static_cast<double>(stretch->outputLatency());
	double margin = std::ceil(0.5 * playback_rate) + 8.0;
	double result = std::ceil(needed) + margin;
	if (result > static_cast<double>(std::numeric_limits<int>::max())) return 0;
	return static_cast<size_t>(result);
}

bool acid_stretch_exact(void* handle, const float* input, size_t input_len, float* output, size_t output_len) {
	auto* stretch = static_cast<SignalsmithStretch*>(handle);
	if (!stretch || !input || !output || input_len == 0 || output_len == 0) return false;
	if (input_len > static_cast<size_t>(std::numeric_limits<int>::max())) return false;
	if (output_len > static_cast<size_t>(std::numeric_limits<int>::max())) return false;

	struct MonoInput {
		const float* samples;
		const float* operator[](int) const { return samples; }
	};
	struct MonoOutput {
		float* samples;
		float* operator[](int) { return samples; }
	};

	return stretch->exact(
		MonoInput{input},
		static_cast<int>(input_len),
		MonoOutput{output},
		static_cast<int>(output_len)
	);
}

} // extern "C"
