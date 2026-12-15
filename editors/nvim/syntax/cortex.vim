" Cortex syntax for Neovim and Vim
if exists("b:current_syntax")
  finish
endif

syntax keyword cortexKeyword if elif else otherwise then repeat while loop for in
syntax keyword cortexKeyword return ret break continue try catch throw raise match
syntax keyword cortexKeyword use input async await test pass lambda
syntax keyword cortexKeyword set let
syntax keyword cortexNatural is greater more less than at least most equal equals
syntax keyword cortexNatural each times time to from be
syntax keyword cortexOperatorWord and or not
syntax keyword cortexConstant true false null
syntax keyword cortexVariable me
syntax keyword cortexType func function method fn class property inherit

syntax match cortexComment "#.*$"
syntax match cortexString /"\([^"\\]\|\\.\)*"/
syntax match cortexNumber /\<\d\+\%(\.\d\+\)\?\>/
syntax match cortexFunction /\v<(func|function|method|fn)\s+\zs\w+/
syntax match cortexClass /\v<class>\s+\zs\w+/
syntax match cortexOperator /==\|!=\|<=\|>=\|&&\|||\|\/\/\|\*\*\|[+\-*/%<>=!]/
syntax match cortexPunctuation /[.,:;]/
syntax match cortexPunctuation /[{}\[\]()]/

highlight default link cortexKeyword Keyword
highlight default link cortexNatural Keyword
highlight default link cortexOperatorWord Operator
highlight default link cortexConstant Constant
highlight default link cortexVariable Identifier
highlight default link cortexType StorageType
highlight default link cortexComment Comment
highlight default link cortexString String
highlight default link cortexNumber Number
highlight default link cortexFunction Function
highlight default link cortexClass Type
highlight default link cortexOperator Operator
highlight default link cortexPunctuation Delimiter

let b:current_syntax = "cortex"
