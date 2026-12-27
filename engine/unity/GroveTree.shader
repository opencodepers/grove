// Grove tree, lit and moving in the wind, for Universal RP.
// Written for Unity 6 LTS (6000.3) with URP 17. The same code compiles on
// Unity 2022.3 with URP 14.
//
// Use one material for the bark mesh and one for the leaves mesh:
//   bark   : Is Leaf Mesh = 0, Cull = Back,  Alpha Cutoff = 0
//   leaves : Is Leaf Mesh = 1, Cull = Off,   Alpha Cutoff = 0.5
// The LOD meshes and the billboard use the same two materials.

Shader "Grove/Tree Wind (URP)"
{
    Properties
    {
        [MainTexture] _BaseMap ("Base Map", 2D) = "white" {}
        [MainColor] _BaseColor ("Base Color", Color) = (1, 1, 1, 1)
        _Cutoff ("Alpha Cutoff", Range(0, 1)) = 0.5
        [Enum(UnityEngine.Rendering.CullMode)] _Cull ("Cull", Float) = 2
        _GroveLeaf ("Is Leaf Mesh (0 bark, 1 leaves)", Range(0, 1)) = 0
        _GroveWindStrength ("Wind Strength", Range(0, 1)) = 0.5
        _GroveWindSpeed ("Wind Speed", Range(0.05, 3)) = 1
        _GroveWindDirection ("Wind Direction (degrees)", Range(0, 360)) = 45
        _GroveWindGust ("Gust Amount", Range(0, 1)) = 0.3
        _GroveWindGustScale ("Gust Scale", Range(0.1, 3)) = 1
        _GroveWindGustStrength ("Gust Strength (travelling)", Range(0, 1)) = 0.35
        _GroveWindGustLength ("Gust Length (metres)", Range(2, 120)) = 12
        _GroveWindGustSpeed ("Gust Speed (metres per second)", Range(0, 60)) = 6
        _GroveWindOrigin ("Tree Origin (x, z metres)", Vector) = (0, 0, 0, 0)
        _GroveWindSeed ("Tree Seed (turns, 0 to 1)", Range(0, 1)) = 0
        _GroveWindTrunk ("Trunk Sway", Range(0, 2)) = 1
        _GroveWindFlutter ("Leaf Flutter", Range(0, 2)) = 1
    }

    SubShader
    {
        Tags
        {
            "RenderType" = "TransparentCutout"
            "Queue" = "AlphaTest"
            "RenderPipeline" = "UniversalPipeline"
            "UniversalMaterialType" = "Lit"
            "IgnoreProjector" = "True"
        }

        // This block runs before every pass below.
        HLSLINCLUDE
        #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
        #include "GroveWind.hlsl"

        CBUFFER_START(UnityPerMaterial)
            float4 _BaseMap_ST;
            half4 _BaseColor;
            half _Cutoff;
            float _Cull;
            float _GroveLeaf;
            float _GroveWindStrength;
            float _GroveWindSpeed;
            float _GroveWindDirection;
            float _GroveWindGust;
            float _GroveWindGustScale;
            float _GroveWindGustStrength;
            float _GroveWindGustLength;
            float _GroveWindGustSpeed;
            float4 _GroveWindOrigin;
            float _GroveWindSeed;
            float _GroveWindTrunk;
            float _GroveWindFlutter;
        CBUFFER_END

        TEXTURE2D(_BaseMap);
        SAMPLER(sampler_BaseMap);

        struct GroveAttributes
        {
            float4 positionOS : POSITION;
            float3 normalOS : NORMAL;
            float2 uv : TEXCOORD0;
            float2 uv1 : TEXCOORD1;
            float2 uv2 : TEXCOORD2;
            float2 uv3 : TEXCOORD3;
            float2 uv4 : TEXCOORD4;
            UNITY_VERTEX_INPUT_INSTANCE_ID
        };

        // Bend the vertex with the baked wind channels, in object space, then
        // hand the result to the rest of the shader.
        float3 GroveApplyWind(GroveAttributes v)
        {
            float3 direction = GroveWindDirection(_GroveWindDirection);
            float3 offset = GroveWindOffset(
                v.positionOS.xyz,
                v.uv1,
                v.uv2,
                v.uv3,
                v.uv4,
                _GroveLeaf,
                direction,
                _GroveWindStrength,
                _GroveWindSpeed,
                _GroveWindGust,
                _GroveWindGustScale,
                _GroveWindGustStrength,
                _GroveWindGustLength,
                _GroveWindGustSpeed,
                _GroveWindOrigin.xy,
                _GroveWindSeed,
                _GroveWindTrunk,
                _GroveWindFlutter,
                _Time.y);
            return v.positionOS.xyz + offset;
        }
        ENDHLSL

        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            Cull [_Cull]
            ZWrite On
            ZTest LEqual

            HLSLPROGRAM
            #pragma target 3.0
            #pragma vertex GroveForwardVert
            #pragma fragment GroveForwardFrag
            #pragma multi_compile _ _MAIN_LIGHT_SHADOWS _MAIN_LIGHT_SHADOWS_CASCADE
            #pragma multi_compile_fragment _ _SHADOWS_SOFT
            #pragma multi_compile_fog
            #pragma multi_compile_instancing

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"

            struct Varyings
            {
                float4 positionCS : SV_POSITION;
                float2 uv : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
                float3 normalWS : TEXCOORD2;
                float fogFactor : TEXCOORD3;
                UNITY_VERTEX_INPUT_INSTANCE_ID
            };

            Varyings GroveForwardVert(GroveAttributes v)
            {
                Varyings o;
                UNITY_SETUP_INSTANCE_ID(v);
                UNITY_TRANSFER_INSTANCE_ID(v, o);

                float3 positionOS = GroveApplyWind(v);
                VertexPositionInputs positions = GetVertexPositionInputs(positionOS);
                VertexNormalInputs normals = GetVertexNormalInputs(v.normalOS);

                o.positionCS = positions.positionCS;
                o.positionWS = positions.positionWS;
                o.normalWS = normals.normalWS;
                o.uv = TRANSFORM_TEX(v.uv, _BaseMap);
                o.fogFactor = ComputeFogFactor(positions.positionCS.z);
                return o;
            }

            half4 GroveForwardFrag(Varyings input) : SV_Target
            {
                UNITY_SETUP_INSTANCE_ID(input);

                half4 albedo = SAMPLE_TEXTURE2D(_BaseMap, sampler_BaseMap, input.uv) * _BaseColor;
                clip(albedo.a - _Cutoff);

                half3 normalWS = normalize(input.normalWS);

                Light mainLight = GetMainLight(TransformWorldToShadowCoord(input.positionWS));
                half shadow = mainLight.shadowAttenuation;
                half facing = dot(normalWS, mainLight.direction);
                // Leaf cards are double sided, so light either face.
                half diffuse = _GroveLeaf > 0.5 ? saturate(abs(facing)) : saturate(facing);

                half3 lighting = mainLight.color * (diffuse * shadow);
                half3 ambient = SampleSH(normalWS);

                half3 color = albedo.rgb * (lighting + ambient);
                color = MixFog(color, input.fogFactor);
                return half4(color, albedo.a);
            }
            ENDHLSL
        }

        // URP reads the depth texture from this pass. Without it the tree is
        // missing from _CameraDepthTexture, and soft particles and SSAO break.
        Pass
        {
            Name "DepthOnly"
            Tags { "LightMode" = "DepthOnly" }
            Cull [_Cull]
            ZWrite On
            ColorMask 0

            HLSLPROGRAM
            #pragma target 3.0
            #pragma vertex GroveDepthVert
            #pragma fragment GroveDepthFrag
            #pragma multi_compile_instancing

            struct DepthVaryings
            {
                float4 positionCS : SV_POSITION;
            };

            DepthVaryings GroveDepthVert(GroveAttributes v)
            {
                DepthVaryings o;
                UNITY_SETUP_INSTANCE_ID(v);
                o.positionCS = TransformObjectToHClip(GroveApplyWind(v));
                return o;
            }

            half4 GroveDepthFrag(DepthVaryings input) : SV_Target
            {
                return 0;
            }
            ENDHLSL
        }

        Pass
        {
            Name "ShadowCaster"
            Tags { "LightMode" = "ShadowCaster" }
            Cull [_Cull]
            ZWrite On
            ZTest LEqual
            ColorMask 0

            HLSLPROGRAM
            #pragma target 3.0
            #pragma vertex GroveShadowVert
            #pragma fragment GroveShadowFrag
            #pragma multi_compile_instancing

            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Shadows.hlsl"

            float3 _LightDirection;

            struct ShadowVaryings
            {
                float4 positionCS : SV_POSITION;
            };

            ShadowVaryings GroveShadowVert(GroveAttributes v)
            {
                ShadowVaryings o;
                UNITY_SETUP_INSTANCE_ID(v);

                float3 positionOS = GroveApplyWind(v);
                float3 positionWS = TransformObjectToWorld(positionOS);
                float3 normalWS = TransformObjectToWorldNormal(v.normalOS);
                float4 positionCS = TransformWorldToHClip(
                    ApplyShadowBias(positionWS, normalWS, _LightDirection));

                #if UNITY_REVERSED_Z
                positionCS.z = min(positionCS.z, UNITY_NEAR_CLIP_VALUE);
                #else
                positionCS.z = max(positionCS.z, UNITY_NEAR_CLIP_VALUE);
                #endif

                o.positionCS = positionCS;
                return o;
            }

            half4 GroveShadowFrag(ShadowVaryings input) : SV_Target
            {
                return 0;
            }
            ENDHLSL
        }
    }

    FallBack "Universal Render Pipeline/Lit"
}
