cmake_minimum_required(VERSION 3.22)
project(cardfinder C)
# AprilTag (BSD-2), the same vendored copy the iOS clip recorder uses: apps/station-cards/Sources/CAprilTag
set(AT ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../../../../station-cards/Sources/CAprilTag)
file(GLOB AT_SRC ${AT}/*.c ${AT}/common/*.c)
add_library(cardfinder SHARED apriltag_jni.c ${AT_SRC})
target_include_directories(cardfinder PRIVATE ${AT})
target_compile_options(cardfinder PRIVATE -w -O2)
target_link_libraries(cardfinder m)
