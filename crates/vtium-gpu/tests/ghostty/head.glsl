// The text a translation puts between its version lines and its `#line 1`
// directive: a uniform for each of Ghostty's names, then the prelude. It is
// vtium-settings' translation of a shader in Ghostty's dialect, copied from
// `crates/vtium-settings/src/vtlook/ghostty.rs` and its `ghostty/prelude.glsl`
// on the branch that builds the translation, at a5bf5285a. tests/desktop.rs
// joins it as `translate` does. Once the translation is on this branch's
// base, the tests call `translate` and this file goes.
uniform vec3 iResolution;
uniform float iTime;
uniform float iTimeDelta;
uniform float iFrameRate;
uniform int iFrame;
uniform float iChannelTime[4];
uniform vec3 iChannelResolution[4];
uniform vec4 iMouse;
uniform vec4 iDate;
uniform float iSampleRate;
uniform vec4 iCurrentCursor;
uniform vec4 iPreviousCursor;
uniform vec4 iCurrentCursorColor;
uniform vec4 iPreviousCursorColor;
uniform int iCurrentCursorStyle;
uniform int iPreviousCursorStyle;
uniform int iCursorVisible;
uniform float iTimeCursorChange;
uniform float iTimeFocus;
uniform int iFocus;
uniform vec3 iPalette[256];
uniform vec3 iBackgroundColor;
uniform vec3 iForegroundColor;
uniform vec3 iCursorColor;
uniform vec3 iCursorText;
uniform vec3 iSelectionForegroundColor;
uniform vec3 iSelectionBackgroundColor;
// The prelude of a shader in Ghostty's dialect, after the version line and
// the uniforms that the translation writes from its table of Ghostty's
// names. It gives the rest of Ghostty's environment: the cursor styles,
// iChannel0 and the output. The author's file follows it, unchanged, and
// then main().
//
// The prelude defines no function or macro that the author's code calls,
// so every read the author writes is GLSL's own. iChannel0 holds its
// bottom row first, as OpenGL orders a texture, and gl_FragCoord counts
// from the bottom left, which is Ghostty's contract. The GL side hands
// the frame over in that order and turns the output upright again.
//
// References:
// - ADR-1304 D20: the prelude and the names; its note of 2026-12-08 says that vtium does not intercept the shader's reads.

// Ghostty's cursor styles. vtium never gives CURSORSTYLE_LOCK.
#define CURSORSTYLE_BLOCK 0
#define CURSORSTYLE_BLOCK_HOLLOW 1
#define CURSORSTYLE_BAR 2
#define CURSORSTYLE_UNDERLINE 3
#define CURSORSTYLE_LOCK 4

// The pass's input: the frame, or the previous filter's output, with its
// bottom row first. Each read returns linear light, which the texture's
// sRGB format decodes.
uniform sampler2D iChannel0;

// The pixel this pass writes.
out vec4 vtium_color;
