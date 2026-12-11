# Official Vulkan source excerpts

Pin 5adf3d5f0c06dabf6c532aa263d2dcade334341a

## images.adoc lines114..173
114: are _in bounds_.
115:
116:
117: [[images-reads]]
118: == Image Reads
119:
120: Image reads use a set of [eq]#(x,y,z,layer,sample,level)# coordinates,
121: validated as per <<images-coordinate-validation, Image Coordinate
122: Validation>>, and return a converted value for the texel at that coordinate.
123: If the coordinates are out of bounds, behavior of the read is as described
124: in <<shaders-execution-memory-access-bounds, Shader Out-of-Bounds Memory
125: Access>>.
126: ifndef::VKSC_VERSION_1_0[]
127: If the coordinates are in bounds, but the texel is not backed by memory,
128: behavior of the read is as described in <<sparsememory-accessing-unbound>>.
129: endif::VKSC_VERSION_1_0[]
130: Otherwise, the read proceeds as follows.
131:
132:
133: [[images-texel-decode]]
134: === Texel Decode
135:
136: The formatted value of the texel at the [eq]#(x,y,z,layer,sample,level)#
137: coordinate is read and decoded according to the procedures outlined in the
138: <<data-format, Khronos Data Format Specification>>.
139:
140: For sRGB formats, the [eq]#(R,G,B,A)# components are first converted as if
141: they are etext:UNORM formats, and then sRGB to linear conversion is
142: performed on the converted [eq]#(R,G,B)# components, as described in the
143: "`sRGB EOTF`" section of the <<data-format, Khronos Data Format
144: Specification>>.
145:
146:
147: [[images-component-substitution]]
148: === Component Substitution
149:
150: If after conversion, less than four of the [eq]#(R,G,B,A)# components are
151: present, missing components are substituted by the components of
152: [eq]#(0,0,0,1)# for missing [eq]#(R,G,B,A)# components, respectively.
153:
154:
155: [[images-component-encoding]]
156: === Numeric Encoding
157:
158: The values are encoded according to the bit width and
159: <<formats-numericformat, numeric format>> of each component:
160:
161:   * Components with a fixed-point numeric format or with a floating-point
162:     numeric format and a bit width less than or equal to 32 are encoded into
163:     the <<ieee-754, IEEE-754>> binary32 format.
164:   * Components with a floating-point numeric format and a bit width greater
165:     than 32 are encoded into the <<ieee-754, IEEE-754>> binary64 format.
166:   * Components with an integer numeric format and a bit width less than or
167:     equal to 32 are directly encoded as 32-bit integer values with the same
168:     signedness.
169:   * Components with an integer numeric format and a bit width greater than
170:     32 are directly encoded as 64-bit integer values with the same
171:     signedness.
172:
173: These values are then returned as the result of the image read.

## fragops.adoc lines1069..1077
1069: [[fragops-shader-depthreplacement]]
1070: === Depth Replacement
1071:
1072: Writing to the <<interfaces-builtin-variables-fragdepth,code:FragDepth>>
1073: built-in will replace the fragment's calculated depth values for each sample
1074: in the input code:SampleMask.
1075: <<fragops-depth, Depth testing>> performed after the fragment shader for
1076: this fragment will use this new value as [eq]#z~f~#.
1077:

## fragops.adoc lines1911..1955
1911: === Depth Clamping and Range Adjustment
1912:
1913: If slink:VkPipelineRasterizationStateCreateInfo::pname:depthClampEnable is
1914: enabled, [eq]#z~f~# is clamped to [eq]#[z~min~, z~max~]#, where [eq]#z~min~
1915: = min(n,f)#, [eq]#z~max~ = max(n,f)#, and [eq]#n# and [eq]#f# are the
1916: pname:minDepth and pname:maxDepth depth range values of the viewport used by
1917: this fragment, respectively.
1918: ifdef::VK_EXT_depth_clamp_control[]
1919: If the <<features-depthClampControl, pname:depthClampControl>> feature is
1920: enabled and
1921: slink:VkPipelineViewportDepthClampControlCreateInfoEXT::pname:depthClampMode
1922: is ename:VK_DEPTH_CLAMP_MODE_USER_DEFINED_RANGE_EXT, then [eq]#z~min~# and
1923: [eq]#z~max~# are equal to the pname:minDepthClamp and pname:maxDepthClamp
1924: values of the slink:VkDepthClampRangeEXT structure pointed to by
1925: pname:pDepthClampRange.
1926: endif::VK_EXT_depth_clamp_control[]
1927:
1928: ifdef::VK_EXT_depth_clamp_zero_one,VK_KHR_depth_clamp_zero_one[]
1929: If
1930: slink:VkPhysicalDeviceDepthClampZeroOneFeaturesKHR::pname:depthClampZeroOne
1931: is enabled:
1932:
1933: ifdef::VK_EXT_depth_range_unrestricted[]
1934:   * If the depth attachment has a floating-point format and
1935:     apiext:VK_EXT_depth_range_unrestricted is enabled then [eq]#z~f~# is
1936:     unchanged.
1937:   * Otherwise, [eq]#z~f~# is clamped to the range [eq]#[0, 1]#.
1938: endif::VK_EXT_depth_range_unrestricted[]
1939: ifndef::VK_EXT_depth_range_unrestricted[]
1940:   * [eq]#z~f~# is clamped to the range [eq]#[0, 1]#.
1941: endif::VK_EXT_depth_range_unrestricted[]
1942:
1943: Otherwise:
1944: endif::VK_EXT_depth_clamp_zero_one,VK_KHR_depth_clamp_zero_one[]
1945: ifndef::VK_EXT_depth_clamp_zero_one,VK_KHR_depth_clamp_zero_one[]
1946: Following depth clamping:
1947: endif::VK_EXT_depth_clamp_zero_one,VK_KHR_depth_clamp_zero_one[]
1948:
1949:   * If [eq]#z~f~# is not in the range [eq]#[z~min~, z~max~]#, then
1950:     [eq]#z~f~# is <<fundamentals-poison,poison>> following this step.
1951: ifdef::VK_EXT_depth_range_unrestricted[]
1952:   * If the depth attachment has a fixed-point format and [eq]#z~f~# is not
1953:     in the range [eq]#[0, 1]#, then [eq]#z~f~# is
1954:     <<fundamentals-poison,poison>> following this step.
1955: endif::VK_EXT_depth_range_unrestricted[]

## fragops.adoc lines2088..2122
2088: [[fragops-depth-comparison]]
2089: === Depth Comparison
2090:
2091: If the depth test is not enabled, as specified by
2092: ifdef::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2093: flink:vkCmdSetDepthTestEnable or
2094: endif::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2095: slink:VkPipelineDepthStencilStateCreateInfo::pname:depthTestEnable, then
2096: this step is skipped.
2097:
2098: The comparison operation performed is determined by the elink:VkCompareOp
2099: value set by
2100: ifdef::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2101: flink:vkCmdSetDepthCompareOp, or by
2102: endif::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2103: slink:VkPipelineDepthStencilStateCreateInfo::pname:depthCompareOp during
2104: pipeline creation.
2105: [eq]#z~f~# and [eq]#z~a~# are used as the _reference_ and _test_ values,
2106: respectively, in the operation specified by the elink:VkCompareOp.
2107:
2108: If the comparison evaluates to false, the coverage for the sample is set to
2109: `0`.
2110:
2111:
2112: [[fragops-depth-write]]
2113: === Depth Attachment Writes
2114:
2115: If depth writes are enabled, as specified by
2116: ifdef::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2117: flink:vkCmdSetDepthWriteEnable or
2118: endif::VK_GRAPHICS_VERSION_1_3,VK_EXT_extended_dynamic_state,VK_EXT_shader_object[]
2119: slink:VkPipelineDepthStencilStateCreateInfo::pname:depthWriteEnable, and the
2120: comparison evaluated to true, the depth attachment value [eq]#z~a~# is set
2121: to the sample's depth value [eq]#z~f~#.
2122: If there is no depth attachment, no value is written.

## spirvenv.adoc lines3800..3852
3800: ifndef::VK_COMPUTE_VERSION_1_4,VK_KHR_shader_float_controls2[]
3801:   * By default, the implementation may: perform optimizations on half,
3802:     single, or double-precision floating-point instructions that ignore sign
3803:     of a zero, or assume that arguments and results are not NaNs or
3804:     infinities.
3805: ifdef::VK_COMPUTE_VERSION_1_2,VK_KHR_shader_float_controls[]
3806:     If the entry point is declared with the code:SignedZeroInfNanPreserve
3807:     {ExecutionMode}, then NaNs, infinities, and the sign of zero must: not
3808:     be ignored.
3809:   ** All bit-preserving operations except code:OpLoad from the code:Input
3810:      {StorageClass} in the fragment shader stage must: respect the
3811:      code:SignedZeroInfNanPreserve {ExecutionMode}.
3812:   ** The following core SPIR-V instructions must: respect the
3813:      code:SignedZeroInfNanPreserve {ExecutionMode}: code:OpFConvert,
3814:      code:OpFNegate, code:OpFAdd, code:OpFSub, code:OpFMul,
3815: ifdef::VK_KHR_shader_fma[code:OpFmaKHR,]
3816:      code:OpFDiv, code:OpIsNan, code:OpIsInf, code:OpVectorTimesScalar,
3817:      code:OpMatrixTimesScalar, code:OpVectorTimesMatrix,
3818:      code:OpMatrixTimesVector, code:OpMatrixTimesMatrix,
3819:      code:OpOuterProduct, code:OpDot, code:OpFOrdEqual, code:OpFUnordEqual,
3820:      code:OpFOrdNotEqual, code:OpFUnordNotEqual, code:OpFOrdLessThan,
3821:      code:OpFUnordLessThan, code:OpFOrdGreaterThan,
3822:      code:OpFUnordGreaterThan, code:OpFOrdLessThanEqual,
3823:      code:OpFUnordLessThanEqual, code:OpFOrdGreaterThanEqual,
3824:      code:OpFUnordGreaterThanEqual, code:OpGroupNonUniformAllEqual,
3825: ifdef::VK_EXT_shader_subgroup_vote[code:OpSubgroupAllEqualKHR,]
3826:      code:OpGroupNonUniformFMin, code:OpGroupNonUniformFMax,
3827:      code:OpAtomicCompareExchange, code:OpAtomicCompareExchangeWeak,
3828: ifdef::VK_EXT_shader_float_atomic[code:OpAtomicFAddEXT,]
3829: ifdef::VK_EXT_shader_float_atomic[code:OpAtomicFMinEXT,]
3830: ifdef::VK_EXT_shader_float_atomic[code:OpAtomicFMaxEXT,]
3831:      code:OpDPdx, code:OpDPdy, code:OpFwidth, code:OpDPdxFine,
3832:      code:OpDPdyFine, code:OpFwidthFine, code:OpDPdxCoarse,
3833:      code:OpDPdyCoarse, and code:OpFwidthCoarse.
3834: endif::VK_COMPUTE_VERSION_1_2,VK_KHR_shader_float_controls[]
3835: endif::VK_COMPUTE_VERSION_1_4,VK_KHR_shader_float_controls2[]
3836:   * All bit-preserving operations and the following instructions must: not
3837:     flush denormalized values: code:OpConstant, code:OpConstantComposite,
3838:     code:OpSpecConstant, code:OpSpecConstantComposite, and code:OpBitcast.
3839: ifndef::VK_COMPUTE_VERSION_1_2,VK_KHR_shader_float_controls[]
3840:   * Any denormalized value input into a shader or potentially generated by
3841:     any instruction in a shader (except those listed above) may: be flushed
3842:     to 0.
3843:   * The rounding mode cannot: be set, and results will be
3844:     <<spirvenv-correctly-rounded, correctly rounded>>, as described below.
3845:   * [eq]##NaN##s may: not be generated.
3846:     Instructions that operate on a [eq]#NaN# may: not result in a [eq]#NaN#.
3847: endif::VK_COMPUTE_VERSION_1_2,VK_KHR_shader_float_controls[]
3848: ifdef::VK_COMPUTE_VERSION_1_2,VK_KHR_shader_float_controls[]
3849:   * Denormalized values are supported.
3850:   ** By default any denormalized floating-point value input into a shader or
3851:      potentially generated by any instruction (except those listed above) or
3852:      any extended instructions for GLSL in a shader may: be flushed to zero.
