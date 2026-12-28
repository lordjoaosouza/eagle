require 'json'

package = JSON.parse(File.read(File.join(__dir__, '../../../package.json')))

Pod::Spec.new do |s|
  s.name           = 'EagleKit'
  s.version        = package['version']
  s.summary        = 'The Eagle protocol: screen, sound, input and files of your computers'
  s.description    = s.summary
  s.author         = ''
  s.license        = package['license']
  s.homepage       = 'https://github.com/lordjoaosouza/eagle'
  s.platforms      = { :ios => '16.4' }
  s.source         = { git: '' }
  s.static_framework = true
  s.swift_version  = '5.9'

  s.dependency 'ExpoModulesCore'

  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
  s.frameworks = 'VideoToolbox', 'AVFoundation', 'CoreMedia', 'WatchConnectivity'
  s.source_files = "*.swift", "Core/**/*.swift", "Screen/**/*.swift", "Watch/**/*.swift"
  s.exclude_files = "Package.swift"
end
