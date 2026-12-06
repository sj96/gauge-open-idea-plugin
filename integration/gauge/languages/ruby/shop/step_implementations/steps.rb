# Gauge does not take the steps of a file that is only required.
require_relative '../support/only_required'

step 'Buy <n> apples' do |n|
  puts "bought #{n} apples"
end
