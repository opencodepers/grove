#ifndef GROVE_WIND_INCLUDED
#define GROVE_WIND_INCLUDED

// Grove wind for URP, written for Unity 6 LTS (6000.3) with URP 17.
//
// Baked channels, one value per vertex:
//   TEXCOORD1 : (sway, phase)      sway 0..1, phase 0..6.283 radians
//   TEXCOORD2 : (pivot.x, pivot.z) metres
//   TEXCOORD3 : (pivot.y, trunk)   metres, trunk 0..1
//
// In Unity's API the same data is mesh.uv2, mesh.uv3 and mesh.uv4.
// Unity units are metres, so the model-space position is already in metres.

// BEGIN SHARED MATHS
// Grove wind maths. This block is byte for byte the same in
// engine/unity/GroveWind.hlsl and engine/unreal/GroveWind.ush. The test
// engine_sources_agree checks that.

#define GROVE_TIP_TRAVEL 0.55
#define GROVE_FLUTTER 0.07
#define GROVE_TRUNK_TRAVEL 0.03
#define GROVE_ARC_DIP 0.12
#define GROVE_SIDE_SHARE 0.35

// A slow pulse and a faster ripple, both tied to the branch phase.
float GroveGust(float time, float phase, float speed, float gustAmount, float gustScale)
{
    float pulse = sin(time * speed * gustScale * 0.6 + phase * 0.7);
    float ripple = sin(time * speed * gustScale * 1.35 + phase * 1.9);
    return max(1.0 + gustAmount * (0.65 * pulse + 0.35 * ripple), 0.0);
}

// Two smooth waves, so the CPU and the GPU agree on the value. Do not replace
// this with a hash built from frac(sin(x) * 43758.547): the huge number
// amplifies rounding and the engines drift apart.
float GroveLeafGrain(float3 positionMetres, float phase)
{
    float a = positionMetres.x * 3.1 + positionMetres.y * 5.7 + positionMetres.z * 2.3;
    float b = -1.7 * positionMetres.x + 4.3 * positionMetres.y + 6.1 * positionMetres.z;
    return 0.5 * (sin(a * 4.0 + phase * 2.0) + sin(b * 4.0 - phase * 1.3));
}

// The offset in metres for one vertex, in model space.
float3 GroveWindOffset(
    float3 positionMetres,
    float2 uv1,
    float2 uv2,
    float2 uv3,
    float isLeaf,
    float3 direction,
    float strength,
    float speed,
    float gustAmount,
    float gustScale,
    float trunkStrength,
    float flutterStrength,
    float time)
{
    strength = saturate(strength);
    time = max(time, 0.0);

    float phase = uv1.y;
    float3 pivot = float3(uv2.x, uv3.x, uv2.y);
    float3 side = float3(-direction.z, 0.0, direction.x);
    float3 offset = float3(0.0, 0.0, 0.0);

    // Trunk lean: the whole tree moves, with no branch phase. The trunk dial
    // scales only this term; flutterStrength scales only the leaf flutter.
    float trunk = saturate(uv3.y);
    float trunkStrength = saturate(trunkStrength * 0.5) * 2.0;
    if (trunk > 0.0 && trunkStrength > 0.0)
    {
        float gust = GroveGust(time, 0.0, speed, gustAmount, gustScale);
        float wave = sin(time * speed * 1.15);
        float lateral = cos(time * speed * 0.83);
        float lean = GROVE_TRUNK_TRAVEL * trunk * strength * gust * trunkStrength;
        offset += direction * (wave * lean) + side * (lateral * lean * GROVE_SIDE_SHARE);
    }

    // Branch sway: its own phase, and an arc about the pivot.
    float sway = saturate(uv1.x) * strength;
    if (sway > 0.0)
    {
        float gust = GroveGust(time, phase, speed, gustAmount, gustScale);
        float wave = sin(time * speed * 1.15 + phase);
        float lateral = cos(time * speed * 0.83 + phase * 1.7);
        float amplitude = GROVE_TIP_TRAVEL * sway * gust;
        offset += direction * (wave * amplitude) + side * (lateral * amplitude * GROVE_SIDE_SHARE);

        float3 lever = positionMetres - pivot;
        float leverLength = length(lever);
        if (leverLength > 1e-4)
        {
            float arm = length(float2(lever.x, lever.z));
            offset.y -= arm / leverLength * amplitude * GROVE_ARC_DIP * abs(wave);
        }

        if (isLeaf > 0.5)
        {
            float flutterStrength = saturate(flutterStrength * 0.5) * 2.0;
            if (flutterStrength > 0.0)
            {
                float grain = GroveLeafGrain(positionMetres, phase);
                float flutter = sin(time * speed * 4.2 + phase * 2.3 + grain * 3.0);
                float amount = flutter * GROVE_FLUTTER * gust * sway * flutterStrength;
                offset += (direction + side * 0.4) * amount;
                offset.y += amount * 0.6;
            }
        }
    }

    return offset;
}
// END SHARED MATHS

// The wind direction in degrees to a unit vector on the ground plane.
float3 GroveWindDirection(float degrees)
{
    float radians = degrees * 0.0174532925199433;
    return float3(cos(radians), 0.0, sin(radians));
}

#endif // GROVE_WIND_INCLUDED
