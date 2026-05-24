/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"


#include <ctype.h>
#include <stdlib.h>
#include <stdio.h>
#include <limits.h>
#include <rtl/ustrbuf.hxx>
#include <tools/debug.hxx>
#include <vcl/svapp.hxx>
#include <svtools/htmltokn.h>

#include "css1kywd.hxx"
#include "parcss1.hxx"


// Loop-Check: Um Endlos-Schleifen zu vermeiden, wird in jeder
// Schalife geprueft, ob ein Fortschritt in der Eingabe-Position
// stattgefunden hat
#define LOOP_CHECK

#ifdef LOOP_CHECK

#define LOOP_CHECK_DECL \
	xub_StrLen nOldInPos = STRING_MAXLEN;
#define LOOP_CHECK_RESTART \
	nOldInPos = STRING_MAXLEN;
#define LOOP_CHECK_CHECK( where ) \
	DBG_ASSERT( nOldInPos!=nInPos || cNextCh==(sal_Unicode)EOF, where );	\
	if( nOldInPos==nInPos && cNextCh!=(sal_Unicode)EOF )					\
		break;																\
	else																	\
		nOldInPos = nInPos;

#else

#define LOOP_CHECK_DECL
#define LOOP_CHECK_RESTART
#define LOOP_CHECK_CHECK( where )

#endif



const sal_Int32 MAX_LEN = 1024;

/* */

void CSS1Parser::InitRead( const String& rIn )
{
	nlLineNr = 0;
	nlLinePos = 0;

	bWhiteSpace = sal_True; // Wenn noch nichts gelesen wurde ist das wie WS
	bEOF = sal_False;
	eState = CSS1_PAR_WORKING;
	nValue = 0.;

	aIn = rIn;
	nInPos = 0;
	cNextCh = GetNextChar();
	nToken = GetNextToken();
}

sal_Unicode CSS1Parser::GetNextChar()
{
	if( nInPos >= aIn.Len() )
	{
		bEOF = sal_True;
		return (sal_Unicode)EOF;
	}

	sal_Unicode c = aIn.GetChar( nInPos );
	nInPos++;

	if( c == '\n' )
	{
		IncLineNr();
		SetLinePos( 1L );
	}
	else
		IncLinePos();

	return c;
}

/* */



/* */



//
void CSS1Parser::ParseRule()
{
	// selector
	CSS1Selector *pSelector = ParseSelector();
	if( !pSelector )
		return;

	// Selektor verarbeiten
	if( SelectorParsed( pSelector, sal_True ) )
		delete pSelector;

	LOOP_CHECK_DECL

	// [ ',' selector ]*
	while( CSS1_COMMA==nToken && IsParserWorking() )
	{
		LOOP_CHECK_CHECK( "Endlos-Schleife in ParseRule()/selector *" )

		// ',' ueberelesen
		nToken = GetNextToken();

		// selector
		pSelector = ParseSelector();
		if( !pSelector )
			return;

		// Selektor verarbeiten
		if( SelectorParsed( pSelector, sal_False ) )
			delete pSelector;
	}

	// '{'
	if( CSS1_OBRACE != nToken )
		return;
	nToken = GetNextToken();

	// declaration
	String aProperty;
	CSS1Expression *pExpr = ParseDeclaration( aProperty );
	if( !pExpr )
		return;

	// expression verarbeiten
	if( DeclarationParsed( aProperty, pExpr ) )
		delete pExpr;

	LOOP_CHECK_RESTART

	// [ ';' declaration ]*
	while( CSS1_SEMICOLON==nToken && IsParserWorking() )
	{
		LOOP_CHECK_CHECK( "Endlos-Schleife in ParseRule()/declaration *" )

		// ';'
		nToken = GetNextToken();

		// declaration
		if( CSS1_IDENT == nToken )
		{
			CSS1Expression *pExp = ParseDeclaration( aProperty );
			if( pExp )
			{
				// expression verarbeiten
				if( DeclarationParsed( aProperty, pExp ) )
					delete pExp;
			}
		}
	}

	// '}'
	if( CSS1_CBRACE == nToken )
		nToken = GetNextToken();
}



/* */

CSS1Parser::CSS1Parser()
{
}

CSS1Parser::~CSS1Parser()
{
}

/* */

sal_Bool CSS1Parser::ParseStyleSheet( const String& rIn )
{
	String aTmp( rIn );

	sal_Unicode c;
	while( aTmp.Len() &&
		   ( ' '==(c=aTmp.GetChar(0)) || '\t'==c || '\r'==c || '\n'==c ) )
		aTmp.Erase( 0, 1 );

	while( aTmp.Len() && ( ' '==(c=aTmp.GetChar( aTmp.Len()-1))
		   || '\t'==c || '\r'==c || '\n'==c ) )
		aTmp.Erase( aTmp.Len()-1 );

	// SGML-Kommentare entfernen
	if( aTmp.Len() >= 4 &&
		aTmp.CompareToAscii("<!--",4) == COMPARE_EQUAL )
		aTmp.Erase( 0, 4 );

	if( aTmp.Len() >=3 &&
		aTmp.Copy(aTmp.Len()-3).CompareToAscii("-->") == COMPARE_EQUAL )
		aTmp.Erase( aTmp.Len()-3 );

	if( !aTmp.Len() )
		return sal_True;

	InitRead( aTmp );

	ParseStyleSheet();

	return sal_True;
}


sal_Bool CSS1Parser::ParseStyleOption( const String& rIn )
{
	if( !rIn.Len() )
		return sal_True;

	InitRead( rIn );

	String aProperty;
	CSS1Expression *pExpr = ParseDeclaration( aProperty );
	if( !pExpr )
	{
		return sal_False;
	}

	// expression verarbeiten
	if( DeclarationParsed( aProperty, pExpr ) )
		delete pExpr;

	LOOP_CHECK_DECL

	// [ ';' declaration ]*
	while( CSS1_SEMICOLON==nToken && IsParserWorking() )
	{
		LOOP_CHECK_CHECK( "Endlos-Schleife in ParseStyleOption()" )

		nToken = GetNextToken();
		if( CSS1_IDENT==nToken )
		{
			CSS1Expression *pExp = ParseDeclaration( aProperty );
			if( pExp )
			{
				// expression verarbeiten
				if( DeclarationParsed( aProperty, pExp ) )
					delete pExp;
			}
		}
	}

	return sal_True;
}

sal_Bool CSS1Parser::SelectorParsed( const CSS1Selector * /* pSelector */, sal_Bool /*bFirst*/ )
{
	// Selektor loeschen
	return sal_True;
}

sal_Bool CSS1Parser::DeclarationParsed( const String& /*rProperty*/,
									const CSS1Expression * /* pExpr */ )
{
	// Deklaration loeschen
	return sal_True;
}


/* */

CSS1Selector::~CSS1Selector()
{
	delete pNext;
}

/* */

CSS1Expression::~CSS1Expression()
{
	delete pNext;
}

sal_Bool CSS1Expression::GetURL( String& rURL  ) const
{
	DBG_ASSERT( CSS1_URL==eType, "CSS1-Ausruck ist keine Farbe URL" );

	DBG_ASSERT( aValue.CompareIgnoreCaseToAscii( sCSS1_url, 3 ) ==
										COMPARE_EQUAL &&
				aValue.Len() > 5 &&
				'(' == aValue.GetChar(3) &&
				')' == aValue.GetChar(aValue.Len()-1),
				"keine gueltiges URL(...)" );

	sal_Bool bRet = sal_False;

	if( aValue.Len() > 5 )
	{
		rURL = aValue.Copy( 4, aValue.Len()-5 );
		rURL.EraseTrailingChars();
		rURL.EraseLeadingChars();
		bRet = sal_True;
	}

	return bRet;
}

sal_Bool CSS1Expression::GetColor( Color &rColor ) const
{
	DBG_ASSERT( CSS1_IDENT==eType || CSS1_RGB==eType ||
				CSS1_HEXCOLOR==eType || CSS1_STRING==eType,
				"CSS1-Ausruck kann keine Farbe sein" );

	sal_Bool bRet = sal_False;
	sal_uLong nColor = ULONG_MAX;

	switch( eType )
	{
	case CSS1_RGB:
		{
			sal_uInt8 aColors[3] = { 0, 0, 0 };

			DBG_ASSERT( aValue.CompareIgnoreCaseToAscii( sCSS1_rgb, 3 )
											== COMPARE_EQUAL &&
						aValue.Len() > 5 &&
						'(' == aValue.GetChar( 3 ) &&
						')' == aValue.GetChar( aValue.Len()-1),
						"keine gueltiges RGB(...)" );

			String aColorStr( aValue.Copy( 4, aValue.Len()-1 ) );

			xub_StrLen nPos = 0;
			sal_uInt16 nCol = 0;

			while( nCol < 3 && nPos < aColorStr.Len() )
			{
				sal_Unicode c;
				while( nPos < aColorStr.Len() &&
						((c=aColorStr.GetChar(nPos)) == ' ' || c == '\t' ||
						c == '\n' || c== '\r' ) )
					nPos++;

				xub_StrLen nEnd = aColorStr.Search( ',', nPos );
				String aNumber;
				if( STRING_NOTFOUND==nEnd )
				{
					aNumber = aColorStr.Copy(nPos);
					nPos = aColorStr.Len();
				}
				else
				{
					aNumber = aColorStr.Copy( nPos, nEnd-nPos );
					nPos = nEnd+1;
				}

				sal_uInt16 nNumber = (sal_uInt16)aNumber.ToInt32();
				if( aNumber.Search('%') != STRING_NOTFOUND )
				{
					if( nNumber > 100 )
						nNumber = 100;
					nNumber *= 255;
					nNumber /= 100;
				}
				else if( nNumber > 255 )
					nNumber = 255;

				aColors[nCol] = (sal_uInt8)nNumber;
				nCol ++;
			}

			rColor.SetRed( aColors[0] );
			rColor.SetGreen( aColors[1] );
			rColor.SetBlue( aColors[2] );

			bRet = sal_True;	// etwas anderes als eine Farbe kann es nicht sein
		}
		break;

	case CSS1_IDENT:
	case CSS1_STRING:
		{
			String aTmp( aValue );
			aTmp.ToUpperAscii();
			nColor = GetHTMLColor( aTmp );
			bRet = nColor != ULONG_MAX;
		}
		if( bRet || CSS1_STRING != eType || !aValue.Len() ||
			aValue.GetChar( 0 )!='#' )
			break;

	case CSS1_HEXCOLOR:
		{
			// HACK fuer MS-IE: DIe Farbe kann auch in einem String stehen
			xub_StrLen nOffset = CSS1_STRING==eType ? 1 : 0;
			sal_Bool bDouble = aValue.Len()-nOffset == 3;
			xub_StrLen i = nOffset, nEnd = (bDouble ? 3 : 6) + nOffset;

			nColor = 0;
			for( ; i<nEnd; i++ )
			{
				sal_Unicode c = (i<aValue.Len() ? aValue.GetChar(i)
														 : '0' );
				if( c >= '0' && c <= '9' )
					c -= 48;
				else if( c >= 'A' && c <= 'F' )
					c -= 55;
				else if( c >= 'a' && c <= 'f' )
					c -= 87;
				else
					c = 16;

				nColor *= 16;
				if( c<16 )
					nColor += c;
				if( bDouble )
				{
					nColor *= 16;
					if( c<16 )
						nColor += c;
				}
			}
			// bRet = i==6;
			bRet = sal_True;
		}
		break;
	default:
		;
	}


	if( bRet && nColor!=ULONG_MAX )
	{
		rColor.SetRed( (sal_uInt8)((nColor & 0x00ff0000UL) >> 16) );
		rColor.SetGreen( (sal_uInt8)((nColor & 0x0000ff00UL) >> 8) );
		rColor.SetBlue( (sal_uInt8)(nColor & 0x000000ffUL) );
	}

	return bRet;
}
