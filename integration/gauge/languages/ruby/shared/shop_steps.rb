step 'Open the shop as <user>' do |user|
  puts "shop opened by #{user}"
end

step 'Close the shop', 'Shut the shop' do
  puts 'shop closed'
end
