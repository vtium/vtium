// The time's part of the spatial step's prelude, joined into a pass after
// the prelude only when a piece of that pass declares that it reads the
// time. It declares the two uniforms that carry a frame's tick. The names
// a shader reads, vtTime, vtTimeDelta and vtFrame, are defined from them
// before each piece that declares the time and undefined after it, so a
// piece that uses them without declaring the time does not compile.
//
// vtClockTime.x is the time in seconds, wrapped every hour, and .y the
// seconds since the previous frame's tick. vtClockFrame.x is the frame
// count. The frame count is a uint, which travels in a uvec4 because
// vtium's GL interface has no scalar uint input. Each name holds a
// capital letter, which no parameter's uniform can, since a filter's and
// a parameter's names are lowercase.
//
// References:
// - ADR-1305 D1: vtTime, a highp float; vtFrame, a highp uint; vtTimeDelta, a highp float.
// - ADR-1305 D2: the names exist only for a shader that declares the time line.
uniform highp vec2 vtClockTime;
uniform highp uvec4 vtClockFrame;
